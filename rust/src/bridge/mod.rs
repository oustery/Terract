#[cfg(target_os = "android")]
mod android;
mod desktop;

use async_trait::async_trait;
use serde::{Deserialize, Serialize};

#[cfg(target_os = "android")]
pub use android::AndroidBridge;
pub use desktop::DesktopBridge;

/// Device information reported by `GET /api/device`.
/// Field names are camelCase on the wire (Kotlin's JSON uses camelCase).
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct DeviceInfo {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub manufacturer: String,
    #[serde(default)]
    pub os: String,
    #[serde(default)]
    pub api_level: Option<u32>,
    #[serde(default)]
    pub ip: String,
    #[serde(default)]
    pub ips: Vec<String>,
    /// -1 when unknown (e.g. desktop).
    #[serde(default)]
    pub battery_pct: Option<i32>,
    #[serde(default)]
    pub charging: Option<bool>,
}

/// OS capabilities the Rust core needs (clipboard, device info).
///
/// On Android this calls back into Kotlin through JNI; on desktop the
/// in-memory fallback keeps the server fully testable without a device.
#[async_trait]
pub trait SystemBridge: Send + Sync {
    /// Reads the current primary-clip text ("" when empty/unavailable).
    async fn get_clipboard(&self) -> Result<String, String>;

    /// Replaces the primary clip with `text`.
    async fn set_clipboard(&self, text: &str) -> Result<(), String>;

    /// Collects device/network information.
    async fn device_info(&self) -> DeviceInfo;

    /// Optional hook invoked once when the server is stopped — on Android it
    /// lets the foreground service update itself (e.g. stop itself).
    fn on_server_stopped(&self) {}
}
