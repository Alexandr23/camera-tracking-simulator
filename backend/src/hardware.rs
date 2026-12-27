use serde::{Deserialize, Serialize};
use std::process::Command;
use sysinfo::System;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HardwareInfo {
    pub os: String,
    pub arch: String,
    pub cpu_brand: String,
    pub cpu_cores: usize,
    pub ram_bytes: u64,
    pub gpu_vendor: Option<String>,
    pub apple_silicon: bool,
    pub nvidia: bool,
    pub videotoolbox: bool,
    pub hardware_encode: bool,
    pub gstreamer_version: Option<String>,
    pub ffmpeg_version: Option<String>,
}

pub fn detect() -> HardwareInfo {
    let mut sys = System::new_all();
    sys.refresh_all();
    let cpu_brand = sys
        .cpus()
        .first()
        .map(|c| c.brand().to_string())
        .unwrap_or_else(|| "unknown".into());
    let apple_silicon = cfg!(all(target_os = "macos", target_arch = "aarch64"));
    let nvidia = command_ok("nvidia-smi", &["-L"]);
    let videotoolbox = plugin_present("vtenc_h264") || plugin_present("vtdec");
    HardwareInfo {
        os: std::env::consts::OS.into(),
        arch: std::env::consts::ARCH.into(),
        cpu_brand,
        cpu_cores: sys.cpus().len(),
        ram_bytes: sys.total_memory(),
        gpu_vendor: if apple_silicon {
            Some("Apple".into())
        } else if nvidia {
            Some("NVIDIA".into())
        } else {
            None
        },
        apple_silicon,
        nvidia,
        videotoolbox,
        hardware_encode: videotoolbox || plugin_present("nvh264enc"),
        gstreamer_version: gst_version(),
        ffmpeg_version: first_line("ffmpeg", &["-version"]),
    }
}

fn gst_version() -> Option<String> {
    if !gstreamer_ready() {
        return None;
    }
    Some(format!(
        "{}.{}.{}.{}",
        gstreamer::version().0,
        gstreamer::version().1,
        gstreamer::version().2,
        gstreamer::version().3
    ))
}

fn gstreamer_ready() -> bool {
    gstreamer::init().is_ok()
}

fn plugin_present(name: &str) -> bool {
    if gstreamer::init().is_err() {
        return false;
    }
    gstreamer::ElementFactory::find(name).is_some()
}

fn command_ok(bin: &str, args: &[&str]) -> bool {
    Command::new(bin)
        .args(args)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

fn first_line(bin: &str, args: &[&str]) -> Option<String> {
    let output = Command::new(bin).args(args).output().ok()?;
    let text = String::from_utf8_lossy(&output.stdout);
    text.lines().next().map(|s| s.to_string())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResourceSample {
    pub process_cpu_percent: Option<f32>,
    pub per_core_cpu_percent: Vec<f32>,
    pub ram_used_bytes: Option<u64>,
    pub gpu_utilization: Option<f32>,
    pub gpu_memory_bytes: Option<u64>,
    pub temperature_c: Option<f32>,
    pub thermal_throttling: Option<bool>,
    pub power_watts: Option<f32>,
    pub disk_read_bps: Option<u64>,
    pub net_tx_bps: Option<u64>,
}

pub fn sample_resources(sys: &mut System) -> ResourceSample {
    sys.refresh_cpu_all();
    sys.refresh_memory();
    ResourceSample {
        process_cpu_percent: None,
        per_core_cpu_percent: sys.cpus().iter().map(|c| c.cpu_usage()).collect(),
        ram_used_bytes: Some(sys.used_memory()),
        gpu_utilization: None,
        gpu_memory_bytes: None,
        temperature_c: None,
        thermal_throttling: None,
        power_watts: None,
        disk_read_bps: None,
        net_tx_bps: None,
    }
}
