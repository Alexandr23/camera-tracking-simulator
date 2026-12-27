use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LatencyStats {
    pub min_ms: Option<f64>,
    pub max_ms: Option<f64>,
    pub mean_ms: Option<f64>,
    pub p50_ms: Option<f64>,
    pub p95_ms: Option<f64>,
    pub p99_ms: Option<f64>,
    pub sample_count: usize,
}

impl LatencyStats {
    pub fn from_samples(samples: &[f64]) -> Self {
        if samples.is_empty() {
            return Self::default();
        }
        let mut sorted = samples.to_vec();
        sorted.sort_by(|a, b| a.total_cmp(b));
        let n = sorted.len();
        let sum: f64 = sorted.iter().sum();
        Self {
            min_ms: Some(sorted[0]),
            max_ms: Some(sorted[n - 1]),
            mean_ms: Some(sum / n as f64),
            p50_ms: Some(percentile(&sorted, 0.50)),
            p95_ms: Some(percentile(&sorted, 0.95)),
            p99_ms: Some(percentile(&sorted, 0.99)),
            sample_count: n,
        }
    }
}

fn percentile(sorted: &[f64], p: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let idx = ((sorted.len() - 1) as f64 * p).round() as usize;
    sorted[idx.min(sorted.len() - 1)]
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StreamMetrics {
    pub stream_id: String,
    pub state: String,
    pub frames_transmitted: u64,
    pub dropped_frames: u64,
    pub actual_bitrate_bps: Option<u64>,
    pub source_fps: Option<f64>,
    pub sent_fps: Option<f64>,
    pub cpu_percent: Option<f32>,
    pub processing_mode: String,
    pub last_error: Option<String>,
}

impl Default for StreamMetrics {
    fn default() -> Self {
        Self {
            stream_id: String::new(),
            state: "idle".into(),
            frames_transmitted: 0,
            dropped_frames: 0,
            actual_bitrate_bps: None,
            source_fps: None,
            sent_fps: None,
            cpu_percent: None,
            processing_mode: "passthrough".into(),
            last_error: None,
        }
    }
}

#[derive(Debug)]
pub struct FpsCounter {
    window: VecDeque<Instant>,
    window_dur: Duration,
}

impl FpsCounter {
    pub fn new() -> Self {
        Self {
            window: VecDeque::new(),
            window_dur: Duration::from_secs(2),
        }
    }

    pub fn tick(&mut self) {
        let now = Instant::now();
        self.window.push_back(now);
        while let Some(front) = self.window.front() {
            if now.duration_since(*front) > self.window_dur {
                self.window.pop_front();
            } else {
                break;
            }
        }
    }

    pub fn fps(&self) -> Option<f64> {
        if self.window.len() < 2 {
            return None;
        }
        let first = *self.window.front()?;
        let last = *self.window.back()?;
        let dt = last.duration_since(first).as_secs_f64();
        if dt <= 0.0 {
            None
        } else {
            Some((self.window.len() - 1) as f64 / dt)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn latency_percentiles() {
        let stats = LatencyStats::from_samples(&[10.0, 20.0, 30.0, 40.0, 50.0]);
        assert_eq!(stats.sample_count, 5);
        assert_eq!(stats.min_ms, Some(10.0));
        assert_eq!(stats.max_ms, Some(50.0));
        assert_eq!(stats.p50_ms, Some(30.0));
    }
}
