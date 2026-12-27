use video_stream_simulator::contract::{default_port, CONTRACT_VERSION, DEFAULT_PORT_BASE};
use video_stream_simulator::pipeline::{build_description, SourceKind, StreamConfig};

#[test]
fn transport_contract_v1() {
    assert_eq!(CONTRACT_VERSION, "transport.v1");
    assert_eq!(DEFAULT_PORT_BASE, 5000);
    assert_eq!(default_port(0), 5000);
    assert_eq!(default_port(5), 5005);
}

#[test]
fn prepared_file_mode_never_encodes_or_decodes() {
    video_stream_simulator::pipeline::init_gst().unwrap();
    let mut cfg = StreamConfig::default();
    cfg.source_kind = SourceKind::File;
    cfg.source = file!().to_string();
    let (desc, mode) = build_description(&cfg).unwrap();
    assert_eq!(mode, "passthrough");
    for banned in ["vtenc", "x264enc", "avdec", "decodebin", "videoscale", "videorate", "videoconvert"] {
        assert!(!desc.contains(banned), "prepared pipeline contained {banned}: {desc}");
    }
    assert!(desc.contains("h264parse config-interval=-1"));
    assert!(desc.contains("pat-interval=4500"));
}

#[test]
fn prepared_ts_mode_repeats_pat_without_runtime_encode() {
    let asset = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../media/prepared/testsrc/h264/720p/30fps/4mbps.ts");
    if !asset.exists() {
        return;
    }
    let mut cfg = StreamConfig::default();
    cfg.source_kind = SourceKind::File;
    cfg.source = asset.to_string_lossy().into();
    let (desc, mode) = build_description(&cfg).unwrap();
    assert_eq!(mode, "passthrough");
    assert!(desc.contains("mpegtsmux"));
    assert!(desc.contains("pat-interval=4500"));
    assert!(desc.contains("h264parse config-interval=-1"));
    for banned in ["vtenc", "x264enc", "avdec", "decodebin", "videoscale", "videorate", "videoconvert"] {
        assert!(!desc.contains(banned), "prepared ts pipeline contained {banned}: {desc}");
    }
}
