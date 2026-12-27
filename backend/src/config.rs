use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub bind_address: String,
    pub api_port: u16,
    pub auth_token: Option<String>,
    pub media_root: PathBuf,
    pub default_destination_ip: String,
    pub preparation_concurrency: usize,
    pub benchmark_mode: bool,
    pub pause_preparation_in_benchmark: bool,
    pub preview_enabled: bool,
    pub metrics_hz: f32,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            bind_address: "127.0.0.1".into(),
            api_port: 8080,
            auth_token: None,
            media_root: PathBuf::from("../media"),
            default_destination_ip: "127.0.0.1".into(),
            preparation_concurrency: 2,
            benchmark_mode: false,
            pause_preparation_in_benchmark: true,
            preview_enabled: false,
            metrics_hz: 2.0,
        }
    }
}

impl AppConfig {
    pub fn load(path: &Path) -> Result<Self> {
        if !path.exists() {
            return Ok(Self::default());
        }
        let raw = fs::read_to_string(path).with_context(|| format!("read {}", path.display()))?;
        Ok(serde_json::from_str(&raw)?)
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(path, serde_json::to_string_pretty(self)?)?;
        Ok(())
    }

    pub fn originals_dir(&self) -> PathBuf {
        self.media_root.join("originals")
    }

    pub fn prepared_dir(&self) -> PathBuf {
        self.media_root.join("prepared")
    }

    pub fn manifests_dir(&self) -> PathBuf {
        self.media_root.join("manifests")
    }
}
