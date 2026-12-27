use crate::pipeline::{StreamConfig, TransportKind};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BandwidthEstimate {
    pub per_stream_bps: Vec<(String, u64)>,
    pub total_bps: u64,
    pub warning: Option<String>,
}

pub fn estimate_stream_bps(cfg: &StreamConfig) -> u64 {
    if cfg.codec.starts_with("raw") || cfg.transport == TransportKind::RtpRaw {
        let bpp = if cfg.codec.contains("rgb") || cfg.codec.contains("bgr") {
            24
        } else {
            12
        };
        return cfg.width as u64 * cfg.height as u64 * bpp * cfg.fps as u64;
    }
    (cfg.bitrate_kbps as u64) * 1000
}

pub fn estimate(streams: &[StreamConfig], link_bps: Option<u64>) -> BandwidthEstimate {
    let per_stream_bps = streams
        .iter()
        .map(|s| (s.id.clone(), estimate_stream_bps(s)))
        .collect::<Vec<_>>();
    let total_bps = per_stream_bps.iter().map(|(_, b)| *b).sum();
    let warning = match link_bps {
        Some(link) if total_bps > link => Some(format!(
            "estimated payload {total_bps} bps exceeds configured link {link} bps"
        )),
        _ if streams.iter().any(|s| s.transport == TransportKind::RtpRaw) => Some(
            "RAW transport requires very high network bandwidth; verify the link before starting"
                .into(),
        ),
        _ => None,
    };
    BandwidthEstimate {
        per_stream_bps,
        total_bps,
        warning,
    }
}
