use crate::metrics::StreamMetrics;
use crate::impairment::ImpairmentProfile;
use crate::pipeline::{
    bus_error, start_pipeline_with_impairment, stop_pipeline, RunningPipeline, StreamConfig,
};
use anyhow::{anyhow, Result};
use dashmap::DashMap;
use parking_lot::Mutex;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Instant;

struct StreamRuntime {
    config: StreamConfig,
    pipeline: Option<RunningPipeline>,
    metrics: StreamMetrics,
    started_at: Option<Instant>,
    last_bytes: u64,
    last_bitrate_at: Instant,
    last_fps_frames: u64,
    last_fps_at: Instant,
}

pub struct StreamManager {
    streams: DashMap<String, Mutex<StreamRuntime>>,
    impairment: Mutex<ImpairmentProfile>,
}

impl StreamManager {
    pub fn new() -> Self {
        Self {
            streams: DashMap::new(),
            impairment: Mutex::new(ImpairmentProfile::default()),
        }
    }

    pub fn set_impairment(&self, profile: ImpairmentProfile) {
        *self.impairment.lock() = profile;
    }

    pub fn impairment(&self) -> ImpairmentProfile {
        self.impairment.lock().clone()
    }

    pub fn upsert(&self, config: StreamConfig) -> Result<()> {
        if self.streams.len() >= crate::contract::MAX_STREAMS && !self.streams.contains_key(&config.id)
        {
            return Err(anyhow!("maximum of 16 streams reached"));
        }
        self.ensure_unique_port(&config)?;
        self.streams.insert(
            config.id.clone(),
            Mutex::new(StreamRuntime {
                metrics: StreamMetrics {
                    stream_id: config.id.clone(),
                    ..Default::default()
                },
                config,
                pipeline: None,
                started_at: None,
                last_bytes: 0,
                last_bitrate_at: Instant::now(),
                last_fps_frames: 0,
                last_fps_at: Instant::now(),
            }),
        );
        Ok(())
    }

    fn ensure_unique_port(&self, config: &StreamConfig) -> Result<()> {
        for item in self.streams.iter() {
            if item.key() == &config.id {
                continue;
            }
            let other = item.value().lock();
            if other.config.destination_ip == config.destination_ip
                && other.config.destination_port == config.destination_port
            {
                return Err(anyhow!(
                    "port conflict on {}:{}",
                    config.destination_ip,
                    config.destination_port
                ));
            }
        }
        Ok(())
    }

    pub fn start(&self, id: &str) -> Result<()> {
        let entry = self
            .streams
            .get(id)
            .ok_or_else(|| anyhow!("unknown stream {id}"))?;
        let mut rt = entry.lock();
        if rt.pipeline.is_some() {
            return Ok(());
        }
        let running = start_pipeline_with_impairment(&rt.config, &self.impairment.lock())?;
        rt.metrics.state = "running".into();
        rt.metrics.processing_mode = running.processing_mode.clone();
        rt.metrics.last_error = None;
        rt.pipeline = Some(running);
        rt.started_at = Some(Instant::now());
        rt.last_bitrate_at = Instant::now();
        rt.last_fps_frames = 0;
        rt.last_fps_at = Instant::now();
        Ok(())
    }

    pub fn stop(&self, id: &str) -> Result<()> {
        let entry = self
            .streams
            .get(id)
            .ok_or_else(|| anyhow!("unknown stream {id}"))?;
        let mut rt = entry.lock();
        if let Some(pipeline) = rt.pipeline.take() {
            stop_pipeline(&pipeline);
        }
        rt.metrics.state = "stopped".into();
        Ok(())
    }

    pub fn restart(&self, id: &str) -> Result<()> {
        self.stop(id)?;
        self.start(id)
    }

    pub fn remove(&self, id: &str) -> Result<()> {
        let _ = self.stop(id);
        self.streams.remove(id);
        Ok(())
    }

    pub fn start_all(&self) -> Vec<(String, String)> {
        let ids: Vec<String> = self.streams.iter().map(|e| e.key().clone()).collect();
        ids.into_iter()
            .filter_map(|id| self.start(&id).err().map(|e| (id, e.to_string())))
            .collect()
    }

    pub fn stop_all(&self) {
        let ids: Vec<String> = self.streams.iter().map(|e| e.key().clone()).collect();
        for id in ids {
            let _ = self.stop(&id);
        }
    }

    pub fn poll(&self) {
        for item in self.streams.iter() {
            let mut rt = item.value().lock();
            let Some(pipeline) = rt.pipeline.as_ref() else {
                continue;
            };
            let bus = bus_error(&pipeline.pipeline);
            let frames = pipeline.frames.load(Ordering::Relaxed);
            let bytes = pipeline.bytes.load(Ordering::Relaxed);
            let loop_playback = rt.config.loop_playback;
            if let Some(err) = bus {
                if err == "eos" && loop_playback {
                    // Seeking prepared files can reset timestamps while the pipeline clock keeps
                    // running, which bursts frames. Restart the pipeline to loop from a clean start.
                    if let Some(pipeline) = rt.pipeline.take() {
                        stop_pipeline(&pipeline);
                    }
                    match start_pipeline_with_impairment(&rt.config, &self.impairment.lock()) {
                        Ok(running) => {
                            rt.pipeline = Some(running);
                            rt.metrics.last_error = None;
                            rt.metrics.state = "running".into();
                            rt.metrics.frames_transmitted = 0;
                            rt.last_bytes = 0;
                            rt.last_fps_frames = 0;
                            rt.last_fps_at = Instant::now();
                        }
                        Err(err) => {
                            rt.metrics.last_error = Some(format!("loop restart failed: {err}"));
                            rt.metrics.state = "error".into();
                        }
                    }
                } else if err != "eos" {
                    rt.metrics.last_error = Some(err);
                    rt.metrics.state = "error".into();
                }
            }
            rt.metrics.frames_transmitted = frames;
            let fps_elapsed = rt.last_fps_at.elapsed().as_secs_f64();
            if fps_elapsed >= 1.0 {
                let delta = frames.saturating_sub(rt.last_fps_frames);
                rt.metrics.sent_fps = Some(delta as f64 / fps_elapsed);
                rt.last_fps_frames = frames;
                rt.last_fps_at = Instant::now();
            }
            let elapsed = rt.last_bitrate_at.elapsed().as_secs_f64();
            if elapsed >= 1.0 {
                let delta = bytes.saturating_sub(rt.last_bytes);
                rt.metrics.actual_bitrate_bps = Some(((delta as f64 * 8.0) / elapsed) as u64);
                rt.last_bytes = bytes;
                rt.last_bitrate_at = Instant::now();
            }
        }
    }

    pub fn snapshot(&self) -> Vec<(StreamConfig, StreamMetrics)> {
        self.streams
            .iter()
            .map(|item| {
                let rt = item.value().lock();
                (rt.config.clone(), rt.metrics.clone())
            })
            .collect()
    }

    pub fn configs(&self) -> Vec<StreamConfig> {
        self.streams
            .iter()
            .map(|item| item.value().lock().config.clone())
            .collect()
    }
}

pub type SharedStreams = Arc<StreamManager>;
