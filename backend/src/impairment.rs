use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImpairmentProfile {
    pub enabled: bool,
    pub packet_loss_pct: f32,
    pub duplication_pct: f32,
    pub reorder_pct: f32,
    pub delay_ms: u32,
    pub jitter_ms: u32,
    pub bandwidth_kbps: Option<u32>,
    pub disconnect_ms: Option<u32>,
}

impl Default for ImpairmentProfile {
    fn default() -> Self {
        Self {
            enabled: false,
            packet_loss_pct: 0.0,
            duplication_pct: 0.0,
            reorder_pct: 0.0,
            delay_ms: 0,
            jitter_ms: 0,
            bandwidth_kbps: None,
            disconnect_ms: None,
        }
    }
}

impl ImpairmentProfile {
    pub fn is_noop(&self) -> bool {
        !self.enabled
            || (self.packet_loss_pct == 0.0
                && self.duplication_pct == 0.0
                && self.reorder_pct == 0.0
                && self.delay_ms == 0
                && self.jitter_ms == 0
                && self.bandwidth_kbps.is_none()
                && self.disconnect_ms.is_none())
    }

    pub fn os_support(&self) -> &'static str {
        if cfg!(target_os = "linux") {
            "linux-tc-netem"
        } else if cfg!(target_os = "macos") {
            "macos-dummynet-optional"
        } else {
            "unavailable"
        }
    }
}
