//! Versioned communication contract shared with the analytics engine by duplication.
pub const CONTRACT_VERSION: &str = "transport.v1";
pub const METADATA_VERSION: u32 = 1;
pub const DEFAULT_PORT_BASE: u16 = 5000;
pub const MAX_STREAMS: usize = 16;
pub const DEFAULT_BIND: &str = "127.0.0.1";

pub fn default_port(index: usize) -> u16 {
    DEFAULT_PORT_BASE + index as u16
}

pub fn is_supported_resolution(width: u32, height: u32) -> bool {
    matches!(
        (width, height),
        (320, 240) | (640, 360) | (640, 480) | (960, 540) | (1280, 720) | (1920, 1080)
    )
}

pub fn is_supported_fps(fps: u32) -> bool {
    matches!(fps, 5 | 10 | 15 | 20 | 25 | 30 | 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_ports_match_contract() {
        assert_eq!(default_port(0), 5000);
        assert_eq!(default_port(5), 5005);
        assert_eq!(CONTRACT_VERSION, "transport.v1");
        assert_eq!(METADATA_VERSION, 1);
    }

    #[test]
    fn rejects_above_full_hd() {
        assert!(is_supported_resolution(1920, 1080));
        assert!(!is_supported_resolution(3840, 2160));
    }
}
