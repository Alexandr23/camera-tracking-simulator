use crate::bandwidth::estimate;
use crate::config::AppConfig;
use crate::contract::CONTRACT_VERSION;
use crate::hardware::{detect, sample_resources};
use crate::impairment::ImpairmentProfile;
use crate::media::{discover_originals, discover_prepared, validate_media_path};
use crate::pipeline::{enumerate_cameras, StreamConfig};
use crate::prepare::{new_job, JobState, PrepareJob, PrepareQueue, PrepareRequest};
use crate::streams::SharedStreams;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::IntoResponse;
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use sysinfo::System;
use tokio::sync::Mutex;
use tower_http::cors::CorsLayer;
use tower_http::services::{ServeDir, ServeFile};

#[derive(Clone)]
pub struct AppState {
    pub config: Arc<Mutex<AppConfig>>,
    pub streams: SharedStreams,
    pub prepare: Arc<PrepareQueue>,
    pub impairment: Arc<Mutex<ImpairmentProfile>>,
    pub config_path: std::path::PathBuf,
}

async fn authorize(state: &AppState, headers: &HeaderMap) -> Result<(), StatusCode> {
    let cfg = state.config.lock().await;
    if let Some(token) = &cfg.auth_token {
        let provided = headers
            .get("authorization")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .trim_start_matches("Bearer ");
        if provided != token {
            return Err(StatusCode::UNAUTHORIZED);
        }
    }
    Ok(())
}

pub fn router(state: AppState, frontend_dir: Option<std::path::PathBuf>) -> Router {
    let mut app = Router::new()
        .route("/api/v1/health", get(health))
        .route("/api/v1/contract", get(contract))
        .route("/api/v1/hardware", get(hardware))
        .route("/api/v1/cameras", get(cameras))
        .route("/api/v1/streams", get(list_streams).post(create_stream))
        .route("/api/v1/streams/{id}", get(get_stream).put(update_stream).delete(delete_stream))
        .route("/api/v1/streams/{id}/start", post(start_stream))
        .route("/api/v1/streams/{id}/stop", post(stop_stream))
        .route("/api/v1/streams/{id}/restart", post(restart_stream))
        .route("/api/v1/streams/start-all", post(start_all))
        .route("/api/v1/streams/stop-all", post(stop_all))
        .route("/api/v1/streams/{id}/duplicate", post(duplicate_stream))
        .route("/api/v1/modes/direct-camera", post(direct_camera_mode))
        .route("/api/v1/modes/prepared-file", post(prepared_file_mode))
        .route("/api/v1/modes/mixed", post(mixed_mode))
        .route("/api/v1/media/originals", get(originals))
        .route("/api/v1/media/prepared", get(prepared))
        .route("/api/v1/prepare/jobs", get(list_jobs).post(enqueue_job))
        .route("/api/v1/prepare/jobs/{id}/cancel", post(cancel_job))
        .route("/api/v1/prepare/jobs/{id}/retry", post(retry_job))
        .route("/api/v1/prepare/matrix", post(enqueue_matrix))
        .route("/api/v1/network/impairment", get(get_impairment).put(set_impairment))
        .route("/api/v1/network/bandwidth", get(bandwidth))
        .route("/api/v1/config", get(get_config).put(put_config))
        .route("/api/v1/benchmark/mode", post(set_benchmark_mode))
        .route("/api/v1/metrics", get(metrics))
        .route("/ws/metrics", get(ws_metrics))
        .layer(CorsLayer::permissive())
        .with_state(state);
    if let Some(dir) = frontend_dir {
        let index = dir.join("index.html");
        app = app.fallback_service(ServeDir::new(dir).fallback(ServeFile::new(index)));
    }
    app
}

async fn health() -> Json<serde_json::Value> {
    Json(serde_json::json!({"ok": true, "service": "video-stream-simulator"}))
}

async fn contract() -> Json<serde_json::Value> {
    Json(serde_json::json!({
        "version": CONTRACT_VERSION,
        "default_ports": [5000,5001,5002,5003,5004,5005],
        "transports": ["mpegts_udp", "rtp_h264", "rtp_h265", "rtp_jpeg", "rtp_raw"]
    }))
}

async fn hardware() -> Json<serde_json::Value> {
    Json(serde_json::to_value(detect()).unwrap())
}

async fn cameras() -> impl IntoResponse {
    match enumerate_cameras() {
        Ok(list) => Json(list).into_response(),
        Err(err) => (StatusCode::INTERNAL_SERVER_ERROR, err.to_string()).into_response(),
    }
}

async fn list_streams(State(state): State<AppState>) -> Json<serde_json::Value> {
    let items = state
        .streams
        .snapshot()
        .into_iter()
        .map(|(config, metrics)| serde_json::json!({"config": config, "metrics": metrics}))
        .collect::<Vec<_>>();
    Json(serde_json::json!({ "streams": items }))
}

async fn create_stream(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(cfg): Json<StreamConfig>,
) -> impl IntoResponse {
    if let Err(code) = authorize(&state, &headers).await {
        return code.into_response();
    }
    match state.streams.upsert(cfg) {
        Ok(()) => StatusCode::CREATED.into_response(),
        Err(err) => (StatusCode::BAD_REQUEST, err.to_string()).into_response(),
    }
}

async fn get_stream(State(state): State<AppState>, Path(id): Path<String>) -> impl IntoResponse {
    match state.streams.snapshot().into_iter().find(|(c, _)| c.id == id) {
        Some((config, metrics)) => Json(serde_json::json!({"config": config, "metrics": metrics})).into_response(),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

async fn update_stream(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(mut cfg): Json<StreamConfig>,
) -> impl IntoResponse {
    if let Err(code) = authorize(&state, &headers).await {
        return code.into_response();
    }
    cfg.id = id.clone();
    let was_running = state
        .streams
        .snapshot()
        .into_iter()
        .any(|(c, m)| c.id == id && m.state == "running");
    let _ = state.streams.stop(&id);
    match state.streams.upsert(cfg) {
        Ok(()) => {
            if was_running {
                let _ = state.streams.start(&id);
            }
            StatusCode::OK.into_response()
        }
        Err(err) => (StatusCode::BAD_REQUEST, err.to_string()).into_response(),
    }
}

async fn delete_stream(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> impl IntoResponse {
    if let Err(code) = authorize(&state, &headers).await {
        return code.into_response();
    }
    let _ = state.streams.remove(&id);
    StatusCode::NO_CONTENT.into_response()
}

async fn start_stream(State(state): State<AppState>, headers: HeaderMap, Path(id): Path<String>) -> impl IntoResponse {
    if let Err(code) = authorize(&state, &headers).await {
        return code.into_response();
    }
    match state.streams.start(&id) {
        Ok(()) => StatusCode::OK.into_response(),
        Err(err) => (StatusCode::BAD_REQUEST, err.to_string()).into_response(),
    }
}

async fn stop_stream(State(state): State<AppState>, Path(id): Path<String>) -> impl IntoResponse {
    match state.streams.stop(&id) {
        Ok(()) => StatusCode::OK.into_response(),
        Err(err) => (StatusCode::BAD_REQUEST, err.to_string()).into_response(),
    }
}

async fn restart_stream(State(state): State<AppState>, Path(id): Path<String>) -> impl IntoResponse {
    match state.streams.restart(&id) {
        Ok(()) => StatusCode::OK.into_response(),
        Err(err) => (StatusCode::BAD_REQUEST, err.to_string()).into_response(),
    }
}

async fn start_all(State(state): State<AppState>) -> Json<serde_json::Value> {
    Json(serde_json::json!({ "errors": state.streams.start_all() }))
}

async fn stop_all(State(state): State<AppState>) -> StatusCode {
    state.streams.stop_all();
    StatusCode::OK
}

async fn duplicate_stream(State(state): State<AppState>, Path(id): Path<String>) -> impl IntoResponse {
    let Some((cfg, _)) = state.streams.snapshot().into_iter().find(|(c, _)| c.id == id) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let existing = state.streams.snapshot().len();
    let mut copy = cfg;
    copy.id = format!("stream-{:02}", existing + 1);
    copy.destination_port = crate::contract::default_port(existing);
    match state.streams.upsert(copy.clone()) {
        Ok(()) => Json(copy).into_response(),
        Err(err) => (StatusCode::BAD_REQUEST, err.to_string()).into_response(),
    }
}

async fn direct_camera_mode(State(state): State<AppState>) -> impl IntoResponse {
    state.streams.stop_all();
    let mut cfg = StreamConfig::default();
    cfg.id = "stream-01".into();
    cfg.source_kind = crate::pipeline::SourceKind::Webcam;
    cfg.source = "0".into();
    cfg.preview = false;
    let _ = state.streams.upsert(cfg.clone());
    match state.streams.start("stream-01") {
        Ok(()) => Json(cfg).into_response(),
        Err(err) => (StatusCode::BAD_REQUEST, err.to_string()).into_response(),
    }
}

#[derive(Deserialize)]
struct PreparedMode {
    path: String,
}

async fn prepared_file_mode(State(state): State<AppState>, Json(body): Json<PreparedMode>) -> impl IntoResponse {
    state.streams.stop_all();
    let mut cfg = StreamConfig::default();
    cfg.id = "stream-01".into();
    cfg.source_kind = crate::pipeline::SourceKind::File;
    cfg.source = body.path;
    cfg.output_mode = crate::pipeline::OutputMode::Passthrough;
    let _ = state.streams.upsert(cfg.clone());
    match state.streams.start("stream-01") {
        Ok(()) => Json(cfg).into_response(),
        Err(err) => (StatusCode::BAD_REQUEST, err.to_string()).into_response(),
    }
}

async fn mixed_mode(State(state): State<AppState>) -> impl IntoResponse {
    state.streams.stop_all();
    let dest = state.config.lock().await.default_destination_ip.clone();
    let mut created = Vec::new();
    let mut webcam = StreamConfig::default();
    webcam.id = "stream-01".into();
    webcam.source_kind = crate::pipeline::SourceKind::Webcam;
    webcam.destination_ip = dest.clone();
    webcam.destination_port = 5000;
    let _ = state.streams.upsert(webcam.clone());
    created.push(webcam);
    let prepared = {
        let cfg = state.config.lock().await;
        crate::media::discover_prepared(&cfg.manifests_dir()).unwrap_or_default()
    };
    for i in 1..6 {
        let mut cfg = StreamConfig::default();
        cfg.id = format!("stream-{:02}", i + 1);
        if let Some(asset) = prepared.first() {
            cfg.source_kind = crate::pipeline::SourceKind::File;
            cfg.source = asset.path.clone();
            cfg.output_mode = crate::pipeline::OutputMode::Passthrough;
            cfg.codec = asset.codec.clone();
        } else {
            cfg.source_kind = crate::pipeline::SourceKind::Synthetic;
            cfg.source = format!("pattern-{}", i);
        }
        cfg.destination_ip = dest.clone();
        cfg.destination_port = crate::contract::default_port(i);
        let _ = state.streams.upsert(cfg.clone());
        created.push(cfg);
    }
    let errors = state.streams.start_all();
    Json(serde_json::json!({ "streams": created, "errors": errors })).into_response()
}

async fn originals(State(state): State<AppState>) -> impl IntoResponse {
    let cfg = state.config.lock().await;
    match discover_originals(&cfg.originals_dir()) {
        Ok(list) => Json(list).into_response(),
        Err(err) => (StatusCode::INTERNAL_SERVER_ERROR, err.to_string()).into_response(),
    }
}

async fn prepared(State(state): State<AppState>) -> impl IntoResponse {
    let cfg = state.config.lock().await;
    match discover_prepared(&cfg.manifests_dir()) {
        Ok(list) => Json(list).into_response(),
        Err(err) => (StatusCode::INTERNAL_SERVER_ERROR, err.to_string()).into_response(),
    }
}

async fn list_jobs(State(state): State<AppState>) -> Json<Vec<PrepareJob>> {
    Json(state.prepare.jobs.lock().await.clone())
}

async fn enqueue_job(
    State(state): State<AppState>,
    Json(req): Json<PrepareRequest>,
) -> impl IntoResponse {
    let cfg = state.config.lock().await.clone();
    if let Err(err) = validate_media_path(&cfg.media_root, std::path::Path::new(&req.source)) {
        return (StatusCode::BAD_REQUEST, err.to_string()).into_response();
    }
    let job = new_job(req, 30.0);
    state.prepare.jobs.lock().await.push(job.clone());
    state.prepare.notify.notify_waiters();
    Json(job).into_response()
}

async fn cancel_job(State(state): State<AppState>, Path(id): Path<String>) -> StatusCode {
    let mut jobs = state.prepare.jobs.lock().await;
    if let Some(job) = jobs.iter_mut().find(|j| j.id == id) {
        job.state = JobState::Cancelled;
        StatusCode::OK
    } else {
        StatusCode::NOT_FOUND
    }
}

async fn retry_job(State(state): State<AppState>, Path(id): Path<String>) -> StatusCode {
    let mut jobs = state.prepare.jobs.lock().await;
    if let Some(job) = jobs.iter_mut().find(|j| j.id == id) {
        job.state = JobState::Queued;
        job.error = None;
        job.progress = 0.0;
        state.prepare.notify.notify_waiters();
        StatusCode::OK
    } else {
        StatusCode::NOT_FOUND
    }
}

#[derive(Deserialize)]
struct MatrixRequest {
    source: String,
    widths: Vec<u32>,
    heights: Vec<u32>,
    fps: Vec<u32>,
    codecs: Vec<String>,
    bitrates_kbps: Vec<u32>,
}

async fn enqueue_matrix(State(state): State<AppState>, Json(matrix): Json<MatrixRequest>) -> Json<serde_json::Value> {
    let mut created = Vec::new();
    for (w, h) in matrix.widths.iter().zip(matrix.heights.iter()) {
        for fps in &matrix.fps {
            for codec in &matrix.codecs {
                for bitrate in &matrix.bitrates_kbps {
                    let req = PrepareRequest {
                        source: matrix.source.clone(),
                        width: *w,
                        height: *h,
                        fps: *fps,
                        codec: codec.clone(),
                        bitrate_kbps: Some(*bitrate),
                        jpeg_quality: Some(5),
                        rate_control: Some("cbr".into()),
                        gop: Some(*fps),
                        hardware: Some(true),
                        preset: Some("veryfast".into()),
                        letterbox: Some(true),
                        allow_upsample: Some(false),
                    };
                    let job = new_job(req, 30.0);
                    created.push(job.id.clone());
                    state.prepare.jobs.lock().await.push(job);
                }
            }
        }
    }
    state.prepare.notify.notify_waiters();
    Json(serde_json::json!({ "jobs": created }))
}

async fn get_impairment(State(state): State<AppState>) -> Json<ImpairmentProfile> {
    Json(state.impairment.lock().await.clone())
}

async fn set_impairment(State(state): State<AppState>, Json(profile): Json<ImpairmentProfile>) -> Json<ImpairmentProfile> {
    *state.impairment.lock().await = profile.clone();
    state.streams.set_impairment(profile.clone());
    Json(profile)
}

async fn bandwidth(State(state): State<AppState>) -> Json<serde_json::Value> {
    Json(serde_json::to_value(estimate(&state.streams.configs(), None)).unwrap())
}

async fn get_config(State(state): State<AppState>) -> Json<AppConfig> {
    Json(state.config.lock().await.clone())
}

async fn put_config(State(state): State<AppState>, Json(cfg): Json<AppConfig>) -> impl IntoResponse {
    if let Err(err) = cfg.save(&state.config_path) {
        return (StatusCode::INTERNAL_SERVER_ERROR, err.to_string()).into_response();
    }
    *state.config.lock().await = cfg;
    StatusCode::OK.into_response()
}

#[derive(Deserialize, Serialize)]
struct BenchmarkMode {
    enabled: bool,
}

async fn set_benchmark_mode(State(state): State<AppState>, Json(body): Json<BenchmarkMode>) -> Json<serde_json::Value> {
    let mut cfg = state.config.lock().await;
    cfg.benchmark_mode = body.enabled;
    if cfg.pause_preparation_in_benchmark {
        *state.prepare.paused.lock().await = body.enabled;
    }
    Json(serde_json::json!({ "benchmark_mode": cfg.benchmark_mode, "preparation_paused": *state.prepare.paused.lock().await }))
}

async fn metrics(State(state): State<AppState>) -> Json<serde_json::Value> {
    let mut sys = System::new_all();
    Json(serde_json::json!({
        "streams": state.streams.snapshot().into_iter().map(|(c,m)| serde_json::json!({"id": c.id, "metrics": m})).collect::<Vec<_>>(),
        "resources": sample_resources(&mut sys),
        "unsupported": ["gpu_utilization", "temperature", "power"]
    }))
}

async fn ws_metrics(ws: WebSocketUpgrade, State(state): State<AppState>) -> impl IntoResponse {
    ws.on_upgrade(move |socket| metrics_socket(socket, state))
}

async fn metrics_socket(mut socket: WebSocket, state: AppState) {
    let hz = state.config.lock().await.metrics_hz.max(1.0);
    let interval = std::time::Duration::from_millis((1000.0 / hz) as u64);
    loop {
        let payload = serde_json::json!({
            "type": "metrics",
            "streams": state.streams.snapshot().into_iter().map(|(c,m)| serde_json::json!({"config": c, "metrics": m})).collect::<Vec<_>>(),
        });
        if socket.send(Message::Text(payload.to_string().into())).await.is_err() {
            break;
        }
        tokio::time::sleep(interval).await;
    }
}
