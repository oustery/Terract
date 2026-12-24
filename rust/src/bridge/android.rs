use super::{DeviceInfo, SystemBridge};
use async_trait::async_trait;
use jni::objects::{GlobalRef, JObject, JString, JValue};
use jni::{JavaVM, JNIEnv};
use std::sync::Arc;

/// Bridge implementation that calls back into the Kotlin `SystemBridge`
/// object through JNI.
///
/// `vm` is the process-wide `JavaVM` (a cheap pointer wrapper) and
/// `object` is a *global* reference to the Kotlin instance passed in from
/// `nativeStart` (`GlobalRef` derefs to a `JObject<'static>` and releases
/// the reference on drop). Tokio worker threads are not attached to the
/// JVM, so every call goes through [`AndroidBridge::with_env`], which
/// attaches the current thread on demand.
pub struct AndroidBridge {
    vm: JavaVM,
    object: GlobalRef,
}

// `vm` is a process-wide pointer and `object` is a global JNI reference;
// both are valid to use from any thread (JNI calls are serialized at the
// call sites).
unsafe impl Send for AndroidBridge {}
unsafe impl Sync for AndroidBridge {}

impl AndroidBridge {
    /// Creates the bridge, converting `object` into a global reference.
    pub fn new(env: &JNIEnv, object: JObject) -> Result<Arc<Self>, String> {
        let vm = env.get_java_vm().map_err(|e| format!("get_java_vm: {e}"))?;
        let global = env.new_global_ref(object).map_err(|e| format!("new_global_ref: {e}"))?;
        Ok(Arc::new(AndroidBridge { vm, object: global }))
    }

    /// Runs `f` with a `JNIEnv`, attaching the current thread to the JVM
    /// when necessary (permanently — tokio worker threads live for the
    /// process lifetime anyway).
    fn with_env<R>(&self, f: impl FnOnce(&mut JNIEnv) -> Result<R, String>) -> Result<R, String> {
        match self.vm.get_env() {
            Ok(env) => f(&mut env),
            Err(_) => {
                let mut env = self
                    .vm
                    .attach_current_thread_permanently()
                    .map_err(|e| format!("attach_current_thread: {e}"))?;
                f(&mut env)
            }
        }
    }
}

#[async_trait]
impl SystemBridge for AndroidBridge {
    async fn get_clipboard(&self) -> Result<String, String> {
        let this = Arc::clone(self);
        tokio::task::spawn_blocking(move || {
            this.with_env(|env| {
                let value = env
                    .call_method(
                        this.object.as_ref(),
                        "getClipboardText",
                        "()Ljava/lang/String;",
                        &[],
                    )
                    .map_err(|e| e.to_string())?;
                let obj = JObject::try_from(value).map_err(|e| e.to_string())?;
                let jstr = JString::from(obj);
                let text = env.get_string(&jstr).map_err(|e| e.to_string())?;
                Ok(text.to_string())
            })
        })
        .await
        .map_err(|e| e.to_string())?
    }

    async fn set_clipboard(&self, text: &str) -> Result<(), String> {
        let this = Arc::clone(self);
        let text = text.to_string();
        tokio::task::spawn_blocking(move || {
            this.with_env(|env| {
                let jstr = env.new_string(&text).map_err(|e| e.to_string())?;
                let arg = JValue::from(&jstr);
                env.call_method(
                    this.object.as_ref(),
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
        let this = Arc::clone(self);
        let result = tokio::task::spawn_blocking(move || {
            this.with_env(|env| {
                let value = env
                    .call_method(
                        this.object.as_ref(),
                        "getDeviceInfoJson",
                        "()Ljava/lang/String;",
                        &[],
                    )
                    .map_err(|e| e.to_string())?;
                let obj = JObject::try_from(value).map_err(|e| e.to_string())?;
                let jstr = JString::from(obj);
                let json = env.get_string(&jstr).map_err(|e| e.to_string())?;
                Ok(serde_json::from_str::<DeviceInfo>(&json.to_string()).unwrap_or_default())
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
        let _ = self.with_env(|env| {
            env.call_method(self.object.as_ref(), "onServerStopped", "()V", &[])
                .map_err(|e| e.to_string())
        });
    }
}
