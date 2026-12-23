use super::{DeviceInfo, SystemBridge};
use async_trait::async_trait;
use std::sync::{Arc, Mutex};

/// In-memory bridge used by the desktop dev binary (no Android around).
#[derive(Default)]
pub struct DesktopBridge {
    clipboard: Arc<Mutex<String>>,
}

impl DesktopBridge {
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }
}

#[async_trait]
impl SystemBridge for DesktopBridge {
    async fn get_clipboard(&self) -> Result<String, String> {
        Ok(self
            .clipboard
            .lock()
            .map(|c| c.clone())
            .unwrap_or_default())
    }

    async fn set_clipboard(&self, text: &str) -> Result<(), String> {
        *self
            .clipboard
            .lock()
            .map_err(|_| "clipboard lock poisoned".to_string())? = text.to_string();
        Ok(())
    }

    async fn device_info(&self) -> DeviceInfo {
        DeviceInfo {
            name: "Desktop".into(),
            manufacturer: "terract-core".into(),
            os: format!(
                "{} {}",
                std::env::consts::OS,
                std::env::consts::ARCH
            ),
            api_level: None,
            ip: "127.0.0.1".into(),
            ips: vec!["127.0.0.1".into()],
            battery_pct: None,
            charging: None,
        }
    }
}
