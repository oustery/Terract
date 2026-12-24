use super::{DeviceInfo, SystemBridge};
use async_trait::async_trait;
use jni::objects::JObject;
use jni::{JNIEnv, JavaVM};
use std::os::raw::c_void;
use std::sync::Arc;

/// Bridge implementation that calls back into the Kotlin `SystemBridge`
/// object through JNI.
///
/// `vm` is the raw `JavaVM*` (valid for the process lifetime) and `object`
/// is a *global* reference to the Kotlin instance passed in from
/// `nativeStart`. Tokio worker threads are not attached to the JVM, so
/// every call goes through [`AndroidBridge::with_env`], which attaches the
/// current thread on demand.
pub struct AndroidBridge {
    vm: *mut c_void,
    object: JObject,
}

// `vm`/`object` are valid for the process lifetime and only ever used from
// behind `&self` (JNI calls are serialized per call site).
unsafe impl Send for AndroidBridge {}
unsafe impl Sync for AndroidBridge {}

impl AndroidBridge {
    /// Creates the bridge, converting `object` into a global reference.
    pub fn new(env: &JNIEnv, object: JObject) -> Result<Arc<Self>, String> {
        let global = env.new_global_ref(object).map_err(|e| e.to_string())?;
        Ok(Arc::new(AndroidBridge {
            vm: env.get_raw(),
            object: global,
        }))
    }

    /// Runs `f` with a `JNIEnv`, attaching the current thread to the JVM
    /// when necessary.
    fn with_env<R>(&self, f: impl FnOnce(&JNIEnv) -> Result<R, String>) -> Result<R, String> {
        let vm = unsafe { JavaVM::from_raw(self.vm) };
        match vm.get_env() {
            Ok(jni::Env::Attached(env)) => f(&env),
            Ok(jni::Env::NotAttached) => {
                let attached = vm
                    .attach_current_thread()
                    .map_err(|e| format!("attach_current_thread: {e}"))?;
                f(attached.env())
            }
            Err(e) => Err(format!("get_env: {e}")),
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
                    .call_method(this.object, "getClipboardText", "()Ljava/lang/String;", [])
                    .map_err(|e| e.to_string())?;
                let jstr = jni::objects::JString::from(value.l());
                let text = env.get_string(&jstr).map_err(|e| e.to_string())?;
                Ok(text.to_string_lossy().into_owned())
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
                env.call_method(
                    this.object,
                    "setClipboardText",
                    "(Ljava/lang/String;)Z",
                    &[jstr.into()],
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
                    .call_method(this.object, "getDeviceInfoJson", "()Ljava/lang/String;", [])
                    .map_err(|e| e.to_string())?;
                let jstr = jni::objects::JString::from(value.l());
                let json = env.get_string(&jstr).map_err(|e| e.to_string())?;
                let json = json.to_string_lossy().into_owned();
                Ok(serde_json::from_str::<DeviceInfo>(&json).unwrap_or_default())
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
            env.call_method(self.object, "onServerStopped", "()V", [])
                .map_err(|e| e.to_string())
        });
    }
}
