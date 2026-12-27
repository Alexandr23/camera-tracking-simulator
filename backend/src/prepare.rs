use crate::config::AppConfig;
use crate::contract::{is_supported_fps, is_supported_resolution};
use crate::media::{profile_name, sha256_file, PreparedAsset};
use anyhow::{anyhow, Result};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Arc;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;
use tokio::sync::{Mutex, Notify};
use tracing::{error, info};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PrepareRequest {
    pub source: String,
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub codec: String,
    pub bitrate_kbps: Option<u32>,
    pub jpeg_quality: Option<u32>,
    pub rate_control: Option<String>,
    pub gop: Option<u32>,
    pub hardware: Option<bool>,
    pub preset: Option<String>,
    pub letterbox: Option<bool>,
    pub allow_upsample: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum JobState {
    Queued,
    Running,
    Completed,
    Failed,
    Cancelled,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PrepareJob {
    pub id: String,
    pub request: PrepareRequest,
    pub state: JobState,
    pub progress: f32,
    pub eta_sec: Option<f32>,
    pub error: Option<String>,
    pub output: Option<String>,
    pub disk_estimate_bytes: Option<u64>,
}

pub struct PrepareQueue {
    pub jobs: Mutex<Vec<PrepareJob>>,
    pub notify: Notify,
    pub paused: Mutex<bool>,
}

impl PrepareQueue {
    pub fn new() -> Self {
        Self {
            jobs: Mutex::new(Vec::new()),
            notify: Notify::new(),
            paused: Mutex::new(false),
        }
    }
}

pub fn estimate_disk_bytes(req: &PrepareRequest, duration_sec: f64) -> u64 {
    if let Some(kbps) = req.bitrate_kbps {
        ((kbps as f64 * 1000.0 / 8.0) * duration_sec * 1.15) as u64
    } else if req.codec.starts_with("raw") {
        let bpp = if req.codec.contains("yuv") { 1.5 } else { 3.0 };
        (req.width as f64 * req.height as f64 * bpp * req.fps as f64 * duration_sec) as u64
    } else {
        (req.width as f64 * req.height as f64 * req.fps as f64 * duration_sec * 0.15) as u64
    }
}

pub fn config_hash(req: &PrepareRequest, source_hash: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(source_hash.as_bytes());
    hasher.update(serde_json::to_vec(req).unwrap_or_default());
    hex::encode(hasher.finalize())
}

pub fn output_path(cfg: &AppConfig, source: &Path, req: &PrepareRequest) -> PathBuf {
    let stem = source.file_stem().unwrap().to_string_lossy();
    let codec_dir = match req.codec.as_str() {
        "h264" => "h264",
        "h265" | "hevc" => "h265",
        "mjpeg" => "mjpeg",
        _ => "raw",
    };
    let ext = match req.codec.as_str() {
        "h264" | "h265" | "hevc" => "ts",
        "mjpeg" => "mkv",
        _ => "raw",
    };
    let bitrate_name = req
        .bitrate_kbps
        .map(|k| {
            if k % 1000 == 0 {
                format!("{}mbps", k / 1000)
            } else {
                format!("{k}kbps")
            }
        })
        .unwrap_or_else(|| "native".into());
    cfg.prepared_dir()
        .join(stem.as_ref())
        .join(codec_dir)
        .join(profile_name(req.height))
        .join(format!("{}fps", req.fps))
        .join(format!("{bitrate_name}.{ext}"))
}

pub async fn probe(path: &Path) -> Result<serde_json::Value> {
    let output = Command::new("ffprobe")
        .args([
            "-v",
            "error",
            "-print_format",
            "json",
            "-show_format",
            "-show_streams",
            path.to_str().unwrap(),
        ])
        .output()
        .await?;
    if !output.status.success() {
        return Err(anyhow!("ffprobe failed"));
    }
    Ok(serde_json::from_slice(&output.stdout)?)
}

fn source_dims(probe: &serde_json::Value) -> (u32, u32, f64, f64) {
    let stream = probe["streams"]
        .as_array()
        .and_then(|s| s.iter().find(|st| st["codec_type"] == "video"));
    let width = stream.and_then(|s| s["width"].as_u64()).unwrap_or(0) as u32;
    let height = stream.and_then(|s| s["height"].as_u64()).unwrap_or(0) as u32;
    let fps = stream
        .and_then(|s| s["avg_frame_rate"].as_str())
        .and_then(parse_ratio)
        .unwrap_or(0.0);
    let duration = probe["format"]["duration"]
        .as_str()
        .and_then(|d| d.parse::<f64>().ok())
        .unwrap_or(0.0);
    (width, height, fps, duration)
}

fn parse_ratio(value: &str) -> Option<f64> {
    let mut parts = value.split('/');
    let n: f64 = parts.next()?.parse().ok()?;
    let d: f64 = parts.next().unwrap_or("1").parse().ok()?;
    if d == 0.0 {
        None
    } else {
        Some(n / d)
    }
}

pub fn validate_request(req: &PrepareRequest, src_w: u32, src_h: u32, src_fps: f64) -> Result<bool> {
    if !is_supported_resolution(req.width, req.height) {
        return Err(anyhow!("unsupported resolution"));
    }
    if !is_supported_fps(req.fps) {
        return Err(anyhow!("unsupported fps"));
    }
    if req.width > src_w || req.height > src_h {
        return Err(anyhow!("refusing to upscale source material"));
    }
    let mut duplicated = false;
    if (req.fps as f64) > src_fps + 0.1 {
        if req.allow_upsample.unwrap_or(false) {
            duplicated = true;
        } else {
            return Err(anyhow!(
                "requested fps exceeds source fps; enable allow_upsample to duplicate frames"
            ));
        }
    }
    Ok(duplicated)
}

pub async fn run_prepare_job(cfg: AppConfig, queue: Arc<PrepareQueue>, job_id: String) -> Result<()> {
    let req = {
        let mut jobs = queue.jobs.lock().await;
        let job = jobs
            .iter_mut()
            .find(|j| j.id == job_id)
            .ok_or_else(|| anyhow!("job missing"))?;
        job.state = JobState::Running;
        job.request.clone()
    };

    let source = PathBuf::from(&req.source);
    let source_probe = probe(&source).await?;
    let (src_w, src_h, src_fps, duration) = source_dims(&source_probe);
    let duplicated = validate_request(&req, src_w, src_h, src_fps)?;
    let source_hash = sha256_file(&source)?;
    let hash = config_hash(&req, &source_hash);
    let out = output_path(&cfg, &source, &req);
    if let Some(parent) = out.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::create_dir_all(cfg.manifests_dir())?;

    if out.exists() {
        let manifest_path = cfg.manifests_dir().join(format!("{hash}.json"));
        if manifest_path.exists() {
            let mut jobs = queue.jobs.lock().await;
            if let Some(job) = jobs.iter_mut().find(|j| j.id == job_id) {
                job.state = JobState::Completed;
                job.progress = 1.0;
                job.output = Some(out.to_string_lossy().into());
            }
            return Ok(());
        }
    }

    let mut args: Vec<String> = vec!["-y".into(), "-i".into(), source.to_string_lossy().into()];
    let letterbox = req.letterbox.unwrap_or(true);
    let vf = if letterbox {
        format!(
            "scale={}:{}:force_original_aspect_ratio=decrease,pad={}:{}:(ow-iw)/2:(oh-ih)/2,fps={}",
            req.width, req.height, req.width, req.height, req.fps
        )
    } else {
        format!("scale={}:{},fps={}", req.width, req.height, req.fps)
    };
    args.extend(["-vf".into(), vf]);

    let hardware = req.hardware.unwrap_or(true);
    match req.codec.as_str() {
        "h264" => {
            if hardware && cfg!(target_os = "macos") {
                args.extend(["-c:v".into(), "h264_videotoolbox".into()]);
            } else {
                args.extend(["-c:v".into(), "libx264".into(), "-preset".into(), req.preset.clone().unwrap_or_else(|| "veryfast".into())]);
            }
            if let Some(kbps) = req.bitrate_kbps {
                args.extend(["-b:v".into(), format!("{kbps}k")]);
            }
            args.extend(["-g".into(), req.gop.unwrap_or(req.fps).to_string(), "-bf".into(), "0".into()]);
            args.extend(["-f".into(), "mpegts".into()]);
        }
        "h265" | "hevc" => {
            if hardware && cfg!(target_os = "macos") {
                args.extend(["-c:v".into(), "hevc_videotoolbox".into()]);
            } else {
                args.extend(["-c:v".into(), "libx265".into()]);
            }
            if let Some(kbps) = req.bitrate_kbps {
                args.extend(["-b:v".into(), format!("{kbps}k")]);
            }
            args.extend(["-g".into(), req.gop.unwrap_or(req.fps).to_string(), "-bf".into(), "0".into()]);
            args.extend(["-f".into(), "mpegts".into()]);
        }
        "mjpeg" => {
            args.extend([
                "-c:v".into(),
                "mjpeg".into(),
                "-q:v".into(),
                req.jpeg_quality.unwrap_or(5).to_string(),
            ]);
        }
        "raw_bgr" => {
            args.extend(["-c:v".into(), "rawvideo".into(), "-pix_fmt".into(), "bgr24".into()]);
        }
        "raw_rgb" => {
            args.extend(["-c:v".into(), "rawvideo".into(), "-pix_fmt".into(), "rgb24".into()]);
        }
        "raw_yuv420" => {
            args.extend(["-c:v".into(), "rawvideo".into(), "-pix_fmt".into(), "yuv420p".into()]);
        }
        other => return Err(anyhow!("unsupported codec {other}")),
    }
    args.push(out.to_string_lossy().into());

    info!(job = %job_id, "ffmpeg {:?}", args);
    let mut child = Command::new("ffmpeg")
        .args(&args)
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()?;
    let stderr = child.stderr.take().unwrap();
    let mut reader = BufReader::new(stderr).lines();
    while let Ok(Some(line)) = reader.next_line().await {
        if let Some(time) = parse_ffmpeg_time(&line) {
            if duration > 0.0 {
                let progress = (time / duration).clamp(0.0, 0.99) as f32;
                let mut jobs = queue.jobs.lock().await;
                if let Some(job) = jobs.iter_mut().find(|j| j.id == job_id) {
                    if job.state == JobState::Cancelled {
                        let _ = child.kill().await;
                        return Ok(());
                    }
                    job.progress = progress;
                    job.eta_sec = Some(((1.0 - progress as f64) * duration) as f32);
                }
            }
        }
    }
    let status = child.wait().await?;
    if !status.success() {
        let mut jobs = queue.jobs.lock().await;
        if let Some(job) = jobs.iter_mut().find(|j| j.id == job_id) {
            job.state = JobState::Failed;
            job.error = Some("ffmpeg failed".into());
        }
        return Err(anyhow!("ffmpeg failed"));
    }

    let out_probe = probe(&out).await.unwrap_or(serde_json::json!({}));
    let actual = out_probe["format"]["bit_rate"]
        .as_str()
        .and_then(|b| b.parse::<f64>().ok())
        .map(|b| b / 1000.0);
    let size = fs::metadata(&out)?.len();
    let asset = PreparedAsset {
        source_name: source.file_name().unwrap().to_string_lossy().into(),
        source_hash,
        width: req.width,
        height: req.height,
        codec: req.codec.clone(),
        pixel_format: "yuv420p".into(),
        fps: req.fps as f64,
        duration_sec: duration,
        requested_bitrate_kbps: req.bitrate_kbps,
        actual_avg_bitrate_kbps: actual,
        peak_bitrate_kbps: actual.map(|v| v * 1.2),
        gop_size: req.gop.or(Some(req.fps)),
        encoder: if hardware { "videotoolbox-or-auto".into() } else { "software".into() },
        encoding_config: serde_json::to_value(&req)?,
        file_size: size,
        prepared_at: Utc::now().to_rfc3339(),
        asset_version: 1,
        path: out.to_string_lossy().into(),
        config_hash: hash.clone(),
        duplicated_frames: duplicated,
    };
    fs::write(
        cfg.manifests_dir().join(format!("{hash}.json")),
        serde_json::to_string_pretty(&asset)?,
    )?;

    let mut jobs = queue.jobs.lock().await;
    if let Some(job) = jobs.iter_mut().find(|j| j.id == job_id) {
        job.state = JobState::Completed;
        job.progress = 1.0;
        job.output = Some(out.to_string_lossy().into());
        job.eta_sec = Some(0.0);
    }
    Ok(())
}

fn parse_ffmpeg_time(line: &str) -> Option<f64> {
    let idx = line.find("time=")?;
    let stamp = line[idx + 5..].split_whitespace().next()?;
    let mut parts = stamp.split(':');
    let h: f64 = parts.next()?.parse().ok()?;
    let m: f64 = parts.next()?.parse().ok()?;
    let s: f64 = parts.next()?.parse().ok()?;
    Some(h * 3600.0 + m * 60.0 + s)
}

pub async fn worker_loop(cfg: AppConfig, queue: Arc<PrepareQueue>) {
    loop {
        if *queue.paused.lock().await {
            tokio::time::sleep(std::time::Duration::from_millis(250)).await;
            continue;
        }
        let next = {
            let jobs = queue.jobs.lock().await;
            jobs.iter()
                .find(|j| j.state == JobState::Queued)
                .map(|j| j.id.clone())
        };
        if let Some(id) = next {
            if let Err(err) = run_prepare_job(cfg.clone(), queue.clone(), id.clone()).await {
                error!(job = %id, "prepare failed: {err}");
                let mut jobs = queue.jobs.lock().await;
                if let Some(job) = jobs.iter_mut().find(|j| j.id == id) {
                    if job.state != JobState::Cancelled {
                        job.state = JobState::Failed;
                        job.error = Some(err.to_string());
                    }
                }
            }
        } else {
            queue.notify.notified().await;
        }
    }
}

pub fn new_job(req: PrepareRequest, duration_hint: f64) -> PrepareJob {
    PrepareJob {
        id: Uuid::new_v4().to_string(),
        disk_estimate_bytes: Some(estimate_disk_bytes(&req, duration_hint)),
        request: req,
        state: JobState::Queued,
        progress: 0.0,
        eta_sec: None,
        error: None,
        output: None,
    }
}
