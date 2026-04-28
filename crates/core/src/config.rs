use serde::{Deserialize, Serialize};
use std::time::Duration;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    pub server_addr: String,
    pub relay_addr: String,
    pub data_dir: String,
    pub handshake_timeout_ms: u64,
    pub heartbeat_interval_ms: u64,
    pub heartbeat_timeout_ms: u64,
    pub max_concurrent_transfers: u32,
    pub default_chunk_size: u32,
    pub default_save_dir: String,
}

impl Default for Config {
    fn default() -> Self {
        let home = dirs::home_dir()
            .unwrap_or_else(|| std::path::PathBuf::from("."));
        let data_dir = home.join(".swiftsend");
        let download_dir = home.join("Downloads");

        Self {
            server_addr: "https://localhost:4433".to_string(),
            relay_addr: "127.0.0.1:4434".to_string(),
            data_dir: data_dir.to_string_lossy().to_string(),
            handshake_timeout_ms: 1500,
            heartbeat_interval_ms: 10000,
            heartbeat_timeout_ms: 30000,
            max_concurrent_transfers: 4,
            default_chunk_size: 4 * 1024 * 1024,
            default_save_dir: download_dir.to_string_lossy().to_string(),
        }
    }
}

impl Config {
    pub fn handshake_timeout(&self) -> Duration {
        Duration::from_millis(self.handshake_timeout_ms)
    }

    pub fn heartbeat_interval(&self) -> Duration {
        Duration::from_millis(self.heartbeat_interval_ms)
    }

    pub fn heartbeat_timeout(&self) -> Duration {
        Duration::from_millis(self.heartbeat_timeout_ms)
    }

    pub fn data_dir_path(&self) -> std::path::PathBuf {
        std::path::PathBuf::from(&self.data_dir)
    }

    pub fn load(path: &std::path::Path) -> Result<Self, crate::error::Error> {
        let content = std::fs::read_to_string(path)
            .map_err(|e| crate::error::Error::Storage(format!("read config: {}", e)))?;
        let config: Config = serde_json::from_str(&content)
            .map_err(|e| crate::error::Error::Serialization(e.to_string()))?;
        Ok(config)
    }

    pub fn save(&self, path: &std::path::Path) -> Result<(), crate::error::Error> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| crate::error::Error::Storage(format!("create config dir: {}", e)))?;
        }
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| crate::error::Error::Serialization(e.to_string()))?;
        std::fs::write(path, json)
            .map_err(|e| crate::error::Error::Storage(format!("write config: {}", e)))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn test_default_config() {
        let config = Config::default();
        assert!(!config.server_addr.is_empty());
        assert_eq!(config.handshake_timeout_ms, 1500);
        assert_eq!(config.max_concurrent_transfers, 4);
    }

    #[test]
    fn test_save_load_config() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("config.json");
        let config = Config::default();
        config.save(&path).unwrap();
        let loaded = Config::load(&path).unwrap();
        assert_eq!(loaded.server_addr, config.server_addr);
        assert_eq!(loaded.handshake_timeout_ms, config.handshake_timeout_ms);
    }

    #[test]
    fn test_durations() {
        let config = Config::default();
        assert_eq!(config.handshake_timeout(), Duration::from_millis(1500));
        assert_eq!(config.heartbeat_interval(), Duration::from_secs(10));
    }
}
