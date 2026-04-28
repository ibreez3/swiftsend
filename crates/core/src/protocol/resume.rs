use crate::error::Error;
use crate::protocol::chunk::ChunkTracker;
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Serialize, Deserialize)]
pub struct ResumeState {
    pub transfer_id: String,
    pub file_name: String,
    pub file_size: u64,
    pub file_sha256: String,
    pub chunk_size: u32,
    pub total_chunks: u32,
    pub received_bitmap: Vec<u8>,
}

impl ResumeState {
    pub fn from_tracker(
        transfer_id: &str,
        file_name: &str,
        file_size: u64,
        file_sha256: &str,
        chunk_size: u32,
        tracker: &ChunkTracker,
    ) -> Self {
        Self {
            transfer_id: transfer_id.to_string(),
            file_name: file_name.to_string(),
            file_size,
            file_sha256: file_sha256.to_string(),
            chunk_size,
            total_chunks: tracker.total_chunks,
            received_bitmap: tracker.serialize_bitmap(),
        }
    }

    pub fn to_tracker(&self) -> ChunkTracker {
        ChunkTracker::deserialize_bitmap(&self.received_bitmap, self.total_chunks)
    }

    pub fn save(&self, dir: &Path) -> Result<(), Error> {
        std::fs::create_dir_all(dir)
            .map_err(|e| Error::Storage(format!("create resume dir: {}", e)))?;
        let path = dir.join(format!("{}.resume", self.transfer_id));
        let json = serde_json::to_string(self)
            .map_err(|e| Error::Serialization(e.to_string()))?;
        std::fs::write(&path, json)
            .map_err(|e| Error::Storage(format!("write resume state: {}", e)))?;
        Ok(())
    }

    pub fn load(dir: &Path, transfer_id: &str) -> Result<Option<Self>, Error> {
        let path = dir.join(format!("{}.resume", transfer_id));
        if !path.exists() {
            return Ok(None);
        }
        let json = std::fs::read_to_string(&path)
            .map_err(|e| Error::Storage(format!("read resume state: {}", e)))?;
        let state: ResumeState = serde_json::from_str(&json)
            .map_err(|e| Error::Serialization(e.to_string()))?;
        Ok(Some(state))
    }

    pub fn remove(dir: &Path, transfer_id: &str) -> Result<(), Error> {
        let path = dir.join(format!("{}.resume", transfer_id));
        if path.exists() {
            std::fs::remove_file(&path)
                .map_err(|e| Error::Storage(format!("remove resume state: {}", e)))?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn test_resume_state_roundtrip() {
        let mut tracker = ChunkTracker::new(12_000_000, 4_000_000);
        tracker.mark_received(0);
        tracker.mark_received(2);

        let state = ResumeState::from_tracker(
            "transfer-123", "test.zip", 12_000_000, "sha256abc", 4_000_000, &tracker,
        );

        let dir = TempDir::new().unwrap();
        state.save(dir.path()).unwrap();

        let loaded = ResumeState::load(dir.path(), "transfer-123").unwrap().unwrap();
        assert_eq!(loaded.transfer_id, "transfer-123");
        assert_eq!(loaded.file_name, "test.zip");

        let restored_tracker = loaded.to_tracker();
        assert!(restored_tracker.is_received(0));
        assert!(!restored_tracker.is_received(1));
        assert!(restored_tracker.is_received(2));
    }

    #[test]
    fn test_load_nonexistent() {
        let dir = TempDir::new().unwrap();
        assert!(ResumeState::load(dir.path(), "nonexistent").unwrap().is_none());
    }

    #[test]
    fn test_remove() {
        let dir = TempDir::new().unwrap();
        let tracker = ChunkTracker::new(4_000_000, 4_000_000);
        let state = ResumeState::from_tracker(
            "t1", "f.txt", 4_000_000, "hash", 4_000_000, &tracker,
        );
        state.save(dir.path()).unwrap();
        ResumeState::remove(dir.path(), "t1").unwrap();
        assert!(ResumeState::load(dir.path(), "t1").unwrap().is_none());
    }
}
