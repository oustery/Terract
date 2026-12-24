use super::{DeviceInfo, SystemBridge};
use async_trait::async_trait;
use jni::objects::{GlobalRef, JObject, JString, JValue};
use jni::{JavaVM, JNIEnv};
use std::borrow::Cow;
use std::sync::Arc;

/// Bridge implementation that calls back into the Kotlin `SystemBridge`
/// object through JNI.
///
/// `vm` is the process-wide `JavaVM` (a cheap pointer wrapper) and
/// `object` is a *global* reference to the Kotlin instance passed in from
/// `nativeStart` (`GlobalRef` derefs to a `JObject<'static>` and releases
/// the reference on drop). Tokio worker threads are not attached to the
/// JVM, so every call goes through [`run_on_jvm`], which attaches the
/// current thread on demand.
pub struct AndroidBridge {
    vm: JavaVM,
    object: GlobalRef,
}

// `vm` is a process-wide pointer and `object` is a global JNI reference;
// both are valid to use from any thread (JNI calls are serialized at the
// call sites).
unsafe impl Send for AndroidBridge {}
unsafe impl Sync for AndroidBridge {}

/// Runs `f` with a `JNIEnv` on the current thread, attaching the thread to
/// the JVM when necessary (permanently — tokio worker threads live for the
/// process lifetime anyway).
fn run_on_jvm<R>(vm: &JavaVM, f: impl FnOnce(&mut JNIEnv) -> Result<R, String>) -> Result<R, String> {
    match vm.get_env() {
        Ok(mut env) => f(&mut env),
        Err(_) => {
            let mut env = vm
                .attach_current_thread_permanently()
                .map_err(|e| format!("attach_current_thread: {e}"))?;
            f(&mut env)
        }
    }
}

impl AndroidBridge {
    /// Creates the bridge, converting `object` into a global reference.
    pub fn new(env: &JNIEnv, object: JObject) -> Result<Arc<Self>, String> {
        let vm = env.get_java_vm().map_err(|e| format!("get_java_vm: {e}"))?;
        let global = env.new_global_ref(object).map_err(|e| format!("new_global_ref: {e}"))?;
        Ok(Arc::new(AndroidBridge { vm, object: global }))
    }

    /// A cheap clone of the JNI handles for use inside a `spawn_blocking`
    /// closure (which must own its data).
    fn parts(&self) -> (JavaVM, GlobalRef) {
        // SAFETY: `vm` is the live process-wide JavaVM* obtained from the
        // JNI environment at startup; it is never null.
        let vm = unsafe { JavaVM::from_raw(self.vm.get_java_vm_pointer()) }
            .expect("JavaVM pointer is valid");
        (vm, self.object.clone())
    }
}

#[async_trait]
impl SystemBridge for AndroidBridge {
    async fn get_clipboard(&self) -> Result<String, String> {
        let (vm, object) = self.parts();
        tokio::task::spawn_blocking(move || {
            run_on_jvm(&vm, |env| {
                let obj: &JObject = object.as_ref();
                let value = env
                    .call_method(obj, "getClipboardText", "()Ljava/lang/String;", &[])
                    .map_err(|e| e.to_string())?;
                let obj = JObject::try_from(value).map_err(|e| e.to_string())?;
                let jstr = JString::from(obj);
                let text = env.get_string(&jstr).map_err(|e| e.to_string())?;
                let cow: Cow<'_, str> = (&*text).into();
                Ok(cow.into_owned())
            })
        })
        .await
        .map_err(|e| e.to_string())?
    }

    async fn set_clipboard(&self, text: &str) -> Result<(), String> {
        let (vm, object) = self.parts();
        let text = text.to_string();
        tokio::task::spawn_blocking(move || {
            run_on_jvm(&vm, |env| {
                let obj: &JObject = object.as_ref();
                let jstr = env.new_string(&text).map_err(|e| e.to_string())?;
                let arg = JValue::from(&jstr);
                env.call_method(
                    obj,
                    "setClipboardText",
                    "(Ljava/lang/String;)Z",
                    std::slice::from_ref(&arg),
                )
                .map_err(|e| e.to_string())?;
                Ok(())
            })
        })
        .await
        .map_err(|e| e.to_string())?
    }

    async fn device_info(&self) -> DeviceInfo {
        let (vm, object) = self.parts();
        let result = tokio::task::spawn_blocking(move || {
            run_on_jvm(&vm, |env| {
                let obj: &JObject = object.as_ref();
                let value = env
                    .call_method(obj, "getDeviceInfoJson", "()Ljava/lang/String;", &[])
                    .map_err(|e| e.to_string())?;
                let obj = JObject::try_from(value).map_err(|e| e.to_string())?;
                let jstr = JString::from(obj);
                let json = env.get_string(&jstr).map_err(|e| e.to_string())?;
                let cow: Cow<'_, str> = (&*json).into();
                Ok(serde_json::from_str::<DeviceInfo>(&cow).unwrap_or_default())
            })
        })
        .await;
        match result {
            Ok(Ok(info)) => info,
            Ok(Err(e)) => {
                tracing::warn!("device_info failed: {e}");
                DeviceInfo::default()
            }
            Err(e) => {
                tracing::warn!("device_info join failed: {e}");
                DeviceInfo::default()
            }
        }
    }

    fn on_server_stopped(&self) {
        // Best effort: the service uses it to stop itself when the server was
        // stopped from the web UI.
        let (vm, object) = self.parts();
        let _ = run_on_jvm(&vm, |env| {
            let obj: &JObject = object.as_ref();
            env.call_method(obj, "onServerStopped", "()V", &[])
                .map_err(|e| e.to_string())
                .map(|_| ())
        });
    }
}
