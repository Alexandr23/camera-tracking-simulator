use anyhow::{anyhow, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

const ORIGINAL_EXTS: &[&str] = &["mp4", "mov", "mkv", "avi", "ts", "mts", "m2ts"];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OriginalAsset {
    pub name: String,
    pub path: String,
    pub size_bytes: u64,
    pub sha256: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PreparedAsset {
    pub source_name: String,
    pub source_hash: String,
    pub width: u32,
    pub height: u32,
    pub codec: String,
    pub pixel_format: String,
    pub fps: f64,
    pub duration_sec: f64,
    pub requested_bitrate_kbps: Option<u32>,
    pub actual_avg_bitrate_kbps: Option<f64>,
    pub peak_bitrate_kbps: Option<f64>,
    pub gop_size: Option<u32>,
    pub encoder: String,
    pub encoding_config: serde_json::Value,
    pub file_size: u64,
    pub prepared_at: String,
    pub asset_version: u32,
    pub path: String,
    pub config_hash: String,
    pub duplicated_frames: bool,
}

pub fn sha256_file(path: &Path) -> Result<String> {
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 1024 * 64];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex::encode(hasher.finalize()))
}

pub fn discover_originals(dir: &Path) -> Result<Vec<OriginalAsset>> {
    fs::create_dir_all(dir)?;
    let mut out = Vec::new();
    for entry in WalkDir::new(dir).min_depth(1).max_depth(1) {
        let entry = entry?;
        if !entry.file_type().is_file() {
            continue;
        }
        let path = entry.path();
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if !ORIGINAL_EXTS.contains(&ext.as_str()) {
            continue;
        }
        let meta = fs::metadata(path)?;
        out.push(OriginalAsset {
            name: path.file_name().unwrap().to_string_lossy().into(),
            path: path.to_string_lossy().into(),
            size_bytes: meta.len(),
            sha256: sha256_file(path)?,
        });
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(out)
}

pub fn discover_prepared(manifests: &Path) -> Result<Vec<PreparedAsset>> {
    fs::create_dir_all(manifests)?;
    let mut out = Vec::new();
    for entry in WalkDir::new(manifests).min_depth(1).max_depth(1) {
        let entry = entry?;
        if entry.path().extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        let raw = fs::read_to_string(entry.path())?;
        if let Ok(asset) = serde_json::from_str::<PreparedAsset>(&raw) {
            if Path::new(&asset.path).exists() {
                out.push(asset);
            }
        }
    }
    Ok(out)
}

pub fn validate_media_path(root: &Path, candidate: &Path) -> Result<PathBuf> {
    let root = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
    let canon = if candidate.exists() {
        candidate.canonicalize()?
    } else {
        candidate.to_path_buf()
    };
    if !canon.starts_with(&root) {
        return Err(anyhow!("path escapes media root"));
    }
    Ok(canon)
}

pub fn profile_name(height: u32) -> &'static str {
    match height {
        240 => "qvga",
        360 => "360p",
        480 => "vga",
        540 => "540p",
        720 => "720p",
        1080 => "1080p",
        _ => "custom",
    }
}

pub fn raw_bitrate_bps(width: u32, height: u32, fps: u32, pixel_format: &str) -> u64 {
    let bpp = match pixel_format {
        "bgr" | "rgb" => 24,
        "yuv420" | "i420" | "nv12" => 12,
        _ => 12,
    };
    width as u64 * height as u64 * bpp as u64 * fps as u64
}
