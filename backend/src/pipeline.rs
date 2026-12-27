use anyhow::{anyhow, Result};
use gstreamer as gst;
use gstreamer::prelude::*;
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use tracing::{info, warn};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SourceKind {
    Webcam,
    Network,
    File,
    Synthetic,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TransportKind {
    MpegtsUdp,
    RtpH264,
    RtpH265,
    RtpJpeg,
    RtpRaw,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum OutputMode {
    Passthrough,
    Normalized,
    Custom,
    Raw,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StreamConfig {
    pub id: String,
    pub source_kind: SourceKind,
    pub source: String,
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub codec: String,
    pub bitrate_kbps: u32,
    pub destination_ip: String,
    pub destination_port: u16,
    pub transport: TransportKind,
    pub output_mode: OutputMode,
    pub hardware_encode: bool,
    pub low_latency: bool,
    pub loop_playback: bool,
    pub preview: bool,
    pub credentials_ref: Option<String>,
}

impl Default for StreamConfig {
    fn default() -> Self {
        Self {
            id: "stream-01".into(),
            source_kind: SourceKind::Webcam,
            source: "0".into(),
            width: 1280,
            height: 720,
            fps: 30,
            codec: "h264".into(),
            bitrate_kbps: 4000,
            destination_ip: "127.0.0.1".into(),
            destination_port: 5000,
            transport: TransportKind::MpegtsUdp,
            output_mode: OutputMode::Custom,
            hardware_encode: true,
            low_latency: true,
            loop_playback: true,
            preview: false,
            credentials_ref: None,
        }
    }
}

pub struct RunningPipeline {
    pub pipeline: gst::Pipeline,
    pub frames: Arc<AtomicU64>,
    pub bytes: Arc<AtomicU64>,
    pub processing_mode: String,
}

pub fn init_gst() -> Result<()> {
    gst::init()?;
    Ok(())
}

pub fn encoder_element(codec: &str, hardware: bool) -> Result<&'static str> {
    init_gst()?;
    match codec {
        "h264" if hardware && factory_exists("vtenc_h264") => Ok("vtenc_h264"),
        "h264" if hardware && factory_exists("nvh264enc") => Ok("nvh264enc"),
        "h264" if factory_exists("x264enc") => Ok("x264enc"),
        "h265" if hardware && factory_exists("vtenc_h265") => Ok("vtenc_h265"),
        "h265" if hardware && factory_exists("nvh265enc") => Ok("nvh265enc"),
        "h265" if factory_exists("x265enc") => Ok("x265enc"),
        "mjpeg" if factory_exists("jpegenc") => Ok("jpegenc"),
        other => Err(anyhow!("no encoder available for {other}")),
    }
}

fn factory_exists(name: &str) -> bool {
    gst::ElementFactory::find(name).is_some()
}

fn camera_src(source: &str) -> String {
    if cfg!(target_os = "macos") {
        let index = source.parse::<i32>().unwrap_or(0);
        format!("avfvideosrc device-index={index} do-timestamp=true")
    } else if Path::new(source).exists() {
        format!("v4l2src device={source} do-timestamp=true")
    } else {
        format!("v4l2src device=/dev/video{source} do-timestamp=true")
    }
}

fn encoder_chain(cfg: &StreamConfig) -> Result<String> {
    let enc = encoder_element(&cfg.codec, cfg.hardware_encode)?;
    let gop = cfg.fps.max(1);
    match enc {
            "vtenc_h264" => Ok(format!(
            "videoconvert ! video/x-raw,format=NV12 ! {enc} realtime=true allow-frame-reordering=false rate-control=cbr bitrate={} max-keyframe-interval={gop} ! h264parse config-interval=1",
            cfg.bitrate_kbps
        )),
        "vtenc_h265" => Ok(format!(
            "videoconvert ! video/x-raw,format=NV12 ! {enc} realtime=true allow-frame-reordering=false rate-control=cbr bitrate={} max-keyframe-interval={gop} ! h265parse config-interval=1",
            cfg.bitrate_kbps
        )),
        "x264enc" => Ok(format!(
            "videoconvert ! {enc} tune=zerolatency speed-preset=ultrafast bitrate={} key-int-max={gop} bframes=0 byte-stream=true ! h264parse config-interval=1",
            cfg.bitrate_kbps
        )),
        "x265enc" => Ok(format!(
            "videoconvert ! {enc} tune=zerolatency speed-preset=ultrafast bitrate={} key-int-max={gop} ! h265parse config-interval=1",
            cfg.bitrate_kbps
        )),
        "nvh264enc" => Ok(format!(
            "videoconvert ! {enc} zerolatency=true bitrate={} gop-size={gop} bframes=0 ! h264parse config-interval=1",
            cfg.bitrate_kbps
        )),
        "nvh265enc" => Ok(format!(
            "videoconvert ! {enc} zerolatency=true bitrate={} gop-size={gop} ! h265parse config-interval=1",
            cfg.bitrate_kbps
        )),
        "jpegenc" => Ok("videoconvert ! jpegenc quality=85".into()),
        _ => Err(anyhow!("unsupported encoder {enc}")),
    }
}

fn pay_and_sink(cfg: &StreamConfig) -> String {
    let host = &cfg.destination_ip;
    let port = cfg.destination_port;
    match cfg.transport {
        TransportKind::MpegtsUdp => format!(
            "identity name=counter ! mpegtsmux alignment=7 pat-interval=4500 pmt-interval=4500 si-interval=4500 ! identity name=bytes ! udpsink name=sink host={host} port={port} sync=false async=false buffer-size=2097152"
        ),
        TransportKind::RtpH264 => format!(
            "h264parse config-interval=1 ! rtph264pay pt=96 mtu=1200 config-interval=1 ! identity name=counter ! udpsink host={host} port={port} sync=false async=false"
        ),
        TransportKind::RtpH265 => format!(
            "h265parse config-interval=1 ! rtph265pay pt=96 mtu=1200 config-interval=1 ! identity name=counter ! udpsink host={host} port={port} sync=false async=false"
        ),
        TransportKind::RtpJpeg => format!(
            "rtpjpegpay pt=26 mtu=1200 ! identity name=counter ! udpsink host={host} port={port} sync=false async=false"
        ),
        TransportKind::RtpRaw => format!(
            "rtpvrawpay pt=96 mtu=1200 ! identity name=counter ! udpsink host={host} port={port} sync=false async=false"
        ),
    }
}

fn synthetic_pattern(source: &str) -> &'static str {
    match source {
        "smpte" | "pattern-1" | "color-bars" => "smpte",
        "ball" | "pattern-2" => "ball",
        "circular" | "pattern-3" => "circular",
        "blink" | "pattern-4" => "blink",
        "snow" | "pattern-5" => "snow",
        "zone-plate" | "pattern-6" => "zone-plate",
        _ => "smpte",
    }
}

fn parse_for_codec(codec: &str) -> &'static str {
    match codec {
        "h265" | "hevc" => "h265parse",
        "mjpeg" | "jpeg" => "jpegparse",
        _ => "h264parse config-interval=-1",
    }
}

pub fn build_description(cfg: &StreamConfig) -> Result<(String, String)> {
    match cfg.source_kind {
        SourceKind::Webcam => {
            let src = camera_src(&cfg.source);
            let enc = encoder_chain(cfg)?;
            let sink = pay_and_sink(cfg);
            let desc = format!(
                "{src} ! video/x-raw,width={},height={},framerate={}/1 ! queue max-size-buffers=1 leaky=downstream ! {enc} ! {sink}",
                cfg.width, cfg.height, cfg.fps
            );
            Ok((desc, "transcoding".into()))
        }
        SourceKind::Synthetic => {
            let enc = encoder_chain(cfg)?;
            let sink = pay_and_sink(cfg);
            let pattern = synthetic_pattern(&cfg.source);
            let desc = format!(
                "videotestsrc is-live=true pattern={pattern} do-timestamp=true ! video/x-raw,width={},height={},framerate={}/1 ! timeoverlay ! textoverlay text=\"{} {}\" valignment=bottom halignment=left font-desc=\"Sans 18\" ! queue max-size-buffers=1 leaky=downstream ! {enc} ! {sink}",
                cfg.width, cfg.height, cfg.fps, cfg.id, pattern
            );
            Ok((desc, "transcoding".into()))
        }
        SourceKind::File => {
            if !Path::new(&cfg.source).exists() {
                return Err(anyhow!("prepared asset not found: {}", cfg.source));
            }
            let parse = parse_for_codec(&cfg.codec);
            let sink = pay_and_sink(cfg);
            let demux = if cfg.source.ends_with(".ts") {
                "tsdemux latency=0"
            } else if cfg.source.ends_with(".mkv") {
                "matroskademux"
            } else {
                "qtdemux"
            };
            // Prepared File Mode: demux/parse/pace/transmit only. No decode, resize, or encode.
            // Remuxing is required so MPEG-TS UDP datagrams stay at alignment=7 and PAT/PMT repeat.
            let desc = format!(
                "filesrc location=\"{}\" ! {demux} ! {parse} ! identity sync=true ! queue max-size-buffers=4 leaky=downstream ! {sink}",
                cfg.source.replace('"', "")
            );
            Ok((desc, "passthrough".into()))
        }
        SourceKind::Network => {
            let url = cfg.source.replace('"', "");
            if url.starts_with("rtsp://") {
                if cfg.output_mode == OutputMode::Passthrough {
                    let desc = format!(
                        "rtspsrc location=\"{url}\" latency=0 drop-on-latency=true protocols=udp ! rtph264depay ! h264parse config-interval=1 ! {}",
                        pay_and_sink(cfg)
                    );
                    Ok((desc, "passthrough".into()))
                } else {
                    let enc = encoder_chain(cfg)?;
                    let desc = format!(
                        "rtspsrc location=\"{url}\" latency=0 ! decodebin ! videoconvert ! videoscale ! video/x-raw,width={},height={} ! {enc} ! {}",
                        cfg.width,
                        cfg.height,
                        pay_and_sink(cfg)
                    );
                    Ok((desc, "transcoding".into()))
                }
            } else if url.starts_with("udp://") || url.contains("mpegts") {
                let port = url
                    .rsplit(':')
                    .next()
                    .and_then(|p| p.parse::<u16>().ok())
                    .unwrap_or(cfg.destination_port);
                let desc = format!(
                    "udpsrc port={port} caps=\"video/mpegts\" ! tsdemux ! {} ! {}",
                    parse_for_codec(&cfg.codec),
                    pay_and_sink(cfg)
                );
                Ok((desc, "repacketized".into()))
            } else if url.starts_with("http://") || url.starts_with("https://") {
                let enc = encoder_chain(cfg)?;
                let desc = format!(
                    "souphttpsrc location=\"{url}\" is-live=true ! multipartdemux ! jpegdec ! {enc} ! {}",
                    pay_and_sink(cfg)
                );
                Ok((desc, "transcoding".into()))
            } else {
                Err(anyhow!("unsupported network source"))
            }
        }
    }
}

pub fn apply_impairment(desc: &str, profile: &crate::impairment::ImpairmentProfile) -> String {
    if profile.is_noop() {
        return desc.to_string();
    }
    let mut extra = String::new();
    if profile.packet_loss_pct > 0.0 {
        extra.push_str(&format!(
            " ! identity drop-probability={:.4}",
            (profile.packet_loss_pct / 100.0).clamp(0.0, 1.0)
        ));
    }
    if profile.delay_ms > 0 || profile.jitter_ms > 0 {
        extra.push_str(&format!(
            " ! queue min-threshold-time={} max-size-time={} leaky=downstream",
            (profile.delay_ms as u64) * 1_000_000,
            ((profile.delay_ms + profile.jitter_ms) as u64 + 50) * 1_000_000
        ));
    }
    if extra.is_empty() {
        return desc.to_string();
    }
    if desc.contains("! identity name=counter") {
        desc.replacen(
            "! identity name=counter",
            &format!("{extra} ! identity name=counter"),
            1,
        )
    } else {
        format!("{desc}{extra}")
    }
}

pub fn start_pipeline(cfg: &StreamConfig) -> Result<RunningPipeline> {
    start_pipeline_with_impairment(cfg, &crate::impairment::ImpairmentProfile::default())
}

pub fn start_pipeline_with_impairment(
    cfg: &StreamConfig,
    impairment: &crate::impairment::ImpairmentProfile,
) -> Result<RunningPipeline> {
    init_gst()?;
    let (mut desc, mode) = build_description(cfg)?;
    desc = apply_impairment(&desc, impairment);
    info!(stream = %cfg.id, pipeline = %desc, mode = %mode, "starting simulator pipeline");
    let element = gst::parse::launch(&desc)?;
    let pipeline = element
        .downcast::<gst::Pipeline>()
        .map_err(|_| anyhow!("parsed element is not a pipeline"))?;

    let frames = Arc::new(AtomicU64::new(0));
    let bytes = Arc::new(AtomicU64::new(0));
    if let Some(counter) = pipeline.by_name("counter") {
        if let Some(pad) = counter.static_pad("src") {
            let frames_c = frames.clone();
            pad.add_probe(gst::PadProbeType::BUFFER, move |_, info| {
                if info.buffer().is_some() {
                    frames_c.fetch_add(1, Ordering::Relaxed);
                }
                gst::PadProbeReturn::Ok
            });
        }
    }
    if let Some(counter) = pipeline.by_name("bytes") {
        if let Some(pad) = counter.static_pad("src") {
            let bytes_c = bytes.clone();
            pad.add_probe(gst::PadProbeType::BUFFER, move |_, info| {
                if let Some(buf) = info.buffer() {
                    bytes_c.fetch_add(buf.size() as u64, Ordering::Relaxed);
                }
                gst::PadProbeReturn::Ok
            });
        }
    } else if let Some(sink) = pipeline.by_name("sink").or_else(|| find_udpsink(&pipeline)) {
        if let Some(pad) = sink.static_pad("sink") {
            let bytes_c = bytes.clone();
            pad.add_probe(gst::PadProbeType::BUFFER, move |_, info| {
                if let Some(buf) = info.buffer() {
                    bytes_c.fetch_add(buf.size() as u64, Ordering::Relaxed);
                }
                gst::PadProbeReturn::Ok
            });
        }
    }

    pipeline.set_state(gst::State::Playing)?;
    Ok(RunningPipeline {
        pipeline,
        frames,
        bytes,
        processing_mode: mode,
    })
}

fn find_udpsink(pipeline: &gst::Pipeline) -> Option<gst::Element> {
    pipeline
        .iterate_elements()
        .into_iter()
        .flatten()
        .find(|e| e.factory().map(|f| f.name() == "udpsink").unwrap_or(false))
}

pub fn stop_pipeline(running: &RunningPipeline) {
    let _ = running.pipeline.set_state(gst::State::Null);
}

pub fn bus_error(pipeline: &gst::Pipeline) -> Option<String> {
    let bus = pipeline.bus()?;
    while let Some(msg) = bus.pop() {
        match msg.view() {
            gst::MessageView::Error(err) => {
                warn!("pipeline error: {} ({:?})", err.error(), err.debug());
                return Some(err.error().to_string());
            }
            gst::MessageView::Eos(_) => return Some("eos".into()),
            _ => {}
        }
    }
    None
}

pub fn seek_loop(pipeline: &gst::Pipeline) -> Result<()> {
    pipeline.seek_simple(
        gst::SeekFlags::FLUSH | gst::SeekFlags::KEY_UNIT,
        gst::ClockTime::ZERO,
    )?;
    Ok(())
}

pub fn enumerate_cameras() -> Result<Vec<serde_json::Value>> {
    init_gst()?;
    let monitor = gst::DeviceMonitor::new();
    monitor.add_filter(Some("Video/Source"), None);
    monitor.start()?;
    let mut devices = Vec::new();
    for (idx, device) in monitor.devices().into_iter().enumerate() {
        let name = device.display_name().to_string();
        let klass = device.device_class().to_string();
        devices.push(serde_json::json!({
            "index": idx,
            "name": name,
            "class": klass,
            "native": true
        }));
    }
    monitor.stop();
    if devices.is_empty() {
        devices.push(serde_json::json!({
            "index": 0,
            "name": "default-camera",
            "class": "Video/Source",
            "native": true
        }));
    }
    Ok(devices)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prepared_file_pipeline_has_no_encoder_or_decoder() {
        let mut cfg = StreamConfig::default();
        cfg.source_kind = SourceKind::File;
        cfg.source = "/tmp/does-not-exist.ts".into();
        let err = build_description(&cfg).unwrap_err().to_string();
        assert!(err.contains("not found"));

        init_gst().unwrap();
        cfg.source = file!().into();
        let (desc, mode) = build_description(&cfg).unwrap();
        assert_eq!(mode, "passthrough");
        assert!(!desc.contains("vtenc"));
        assert!(!desc.contains("x264enc"));
        assert!(!desc.contains("decode"));
        assert!(!desc.contains("videoscale"));
        assert!(!desc.contains("videorate"));
        assert!(desc.contains("filesrc"));
    }

    #[test]
    fn webcam_pipeline_uses_native_capture() {
        init_gst().unwrap();
        let cfg = StreamConfig::default();
        let (desc, mode) = build_description(&cfg).unwrap();
        assert_eq!(mode, "transcoding");
        if cfg!(target_os = "macos") {
            assert!(desc.contains("avfvideosrc"));
        }
        assert!(!desc.contains("textoverlay"));
    }

    #[test]
    fn synthetic_pipeline_includes_timer_and_identifier() {
        init_gst().unwrap();
        let mut cfg = StreamConfig::default();
        cfg.source_kind = SourceKind::Synthetic;
        cfg.source = "pattern-1".into();
        let (desc, mode) = build_description(&cfg).unwrap();
        assert_eq!(mode, "transcoding");
        assert!(desc.contains("videotestsrc"));
        assert!(desc.contains("pattern=smpte"));
        assert!(desc.contains("timeoverlay"));
        assert!(desc.contains("textoverlay"));
    }

    #[test]
    fn disabled_impairment_does_not_change_pipeline() {
        init_gst().unwrap();
        let cfg = StreamConfig::default();
        let (desc, _) = build_description(&cfg).unwrap();
        let out = apply_impairment(&desc, &crate::impairment::ImpairmentProfile::default());
        assert_eq!(desc, out);
    }
}
