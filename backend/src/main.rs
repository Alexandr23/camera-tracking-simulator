use anyhow::Result;
use clap::Parser;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::Mutex;
use tracing::info;
use video_stream_simulator::api::{router, AppState};
use video_stream_simulator::config::AppConfig;
use video_stream_simulator::impairment::ImpairmentProfile;
use video_stream_simulator::pipeline::{init_gst, StreamConfig};
use video_stream_simulator::prepare::{worker_loop, PrepareQueue};
use video_stream_simulator::streams::StreamManager;

#[derive(Parser, Debug)]
struct Args {
    #[arg(long, default_value = "../configs/default.json")]
    config: PathBuf,
    #[arg(long)]
    frontend: Option<PathBuf>,
}

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env().add_directive("info".parse()?))
        .init();
    let args = Args::parse();
    init_gst()?;

    let mut cfg = AppConfig::load(&args.config)?;
    if !args.config.exists() {
        cfg.media_root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../media");
        cfg.save(&args.config)?;
    }
    std::fs::create_dir_all(cfg.originals_dir())?;
    std::fs::create_dir_all(cfg.prepared_dir())?;
    std::fs::create_dir_all(cfg.manifests_dir())?;

    let streams = Arc::new(StreamManager::new());
    let default_stream = StreamConfig::default();
    streams.upsert(default_stream)?;

    let prepare = Arc::new(PrepareQueue::new());
    for i in 0..cfg.preparation_concurrency.max(1) {
        let cfg_c = cfg.clone();
        let q = prepare.clone();
        tokio::spawn(async move {
            info!("prepare worker {i} started");
            worker_loop(cfg_c, q).await;
        });
    }

    let poll_streams = streams.clone();
    tokio::spawn(async move {
        loop {
            poll_streams.poll();
            tokio::time::sleep(std::time::Duration::from_millis(200)).await;
        }
    });

    let bind = format!("{}:{}", cfg.bind_address, cfg.api_port);
    let state = AppState {
        config: Arc::new(Mutex::new(cfg)),
        streams,
        prepare,
        impairment: Arc::new(Mutex::new(ImpairmentProfile::default())),
        config_path: args.config,
    };
    let frontend = args.frontend.or_else(|| {
        let dist = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../frontend/dist");
        dist.exists().then_some(dist)
    });
    let app = router(state, frontend);
    let addr: SocketAddr = bind.parse()?;
    info!("simulator API listening on http://{addr}");
    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, app).await?;
    Ok(())
}
