//! JNI entry points. Kotlin declares these in
//! `com.oustery.terract.bridge.NativeBridge`; symbol names follow the
//! standard `Java_<package>_<class>_<method>` convention.

use jni::objects::{JClass, JObject, JString};
use jni::sys::{jboolean, jint, jstring};
use jni::JNIEnv;

use crate::bridge::AndroidBridge;
use crate::{Config, INSTANCE};

/// Reason of the last failed `nativeStart` (so the Kotlin UI can show it
/// instead of a silent "stopped").
static LAST_START_ERROR: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

fn set_last_error(msg: &str) {
    if let Ok(mut g) = LAST_START_ERROR.lock() {
        *g = Some(msg.to_string());
    }
}

fn clear_last_error() {
    if let Ok(mut g) = LAST_START_ERROR.lock() {
        *g = None;
    }
}

fn empty_string(env: &JNIEnv) -> jstring {
    env.new_string("")
        .map(|s| s.into_raw())
        .unwrap_or_else(|_| std::ptr::null_mut())
}

#[no_mangle]
pub extern "system" fn Java_com_oustery_terract_bridge_NativeBridge_nativeStart(
    mut env: JNIEnv,
    _class: JClass,
    root_dir: JString,
    http_port: jint,
    ftp_port: jint,
    system_bridge: JObject,
) -> jstring {
    let fail = |env: &JNIEnv, msg: &str| -> jstring {
        eprintln!("terract: nativeStart failed: {msg}");
        set_last_error(msg);
        empty_string(env)
    };

    if http_port as u16 == 0 || ftp_port as u16 == 0 {
        return fail(&env, "invalid port (0)");
    }

    let root = match env.get_string(&root_dir) {
        Ok(s) => {
            let cow: std::borrow::Cow<'_, str> = (&*s).into();
            cow.into_owned()
        }
        Err(e) => return fail(&env, &e.to_string()),
    };

    let token = match crate::generate_token() {
        Ok(t) => t,
        Err(e) => return fail(&env, &e.to_string()),
    };
    let token_for_return = token.clone();

    let bridge = match AndroidBridge::new(&env, system_bridge) {
        Ok(b) => b,
        Err(e) => return fail(&env, &e.to_string()),
    };

    let config = Config {
        root: root.into(),
        http_port: http_port as u16,
        ftp_port: ftp_port as u16,
        token,
        bridge,
    };

    match crate::start(config) {
        Ok(_) => {
            clear_last_error();
            match env.new_string(&token_for_return) {
                Ok(s) => s.into_raw(),
                Err(e) => {
                    eprintln!("terract: cannot return token: {e}");
                    empty_string(&env)
                }
            }
        }
        Err(e) => fail(&env, &e.to_string()),
    }
}

/// The human-readable reason of the last failed `nativeStart` ("" if none or
/// if the last start succeeded).
#[no_mangle]
pub extern "system" fn Java_com_oustery_terract_bridge_NativeBridge_nativeLastError(
    mut env: JNIEnv,
    _class: JClass,
) -> jstring {
    let msg = LAST_START_ERROR
        .lock()
        .ok()
        .and_then(|g| g.clone())
        .unwrap_or_default();
    env.new_string(msg)
        .map(|s| s.into_raw())
        .unwrap_or_else(|_| std::ptr::null_mut())
}

#[no_mangle]
pub extern "system" fn Java_com_oustery_terract_bridge_NativeBridge_nativeStop(
    _env: JNIEnv,
    _class: JClass,
) -> jboolean {
    match INSTANCE.lock().ok().and_then(|mut g| g.take()) {
        Some(terract) => {
            terract.stop();
            1
        }
        None => 0,
    }
}

#[no_mangle]
pub extern "system" fn Java_com_oustery_terract_bridge_NativeBridge_nativeIsRunning(
    _env: JNIEnv,
    _class: JClass,
) -> jboolean {
    if crate::is_running() {
        1
    } else {
        0
    }
}
