use crate::error::Error;
use crate::identity::keypair::Keypair;
use std::path::Path;

pub struct KeyStore {
    dir: std::path::PathBuf,
}

impl KeyStore {
    pub fn new(dir: &Path) -> Self {
        Self {
            dir: dir.to_path_buf(),
        }
    }

    pub fn default_dir() -> std::path::PathBuf {
        let base = dirs::data_local_dir()
            .unwrap_or_else(|| std::path::PathBuf::from("."));
        base.join("swiftsend")
    }

    pub fn save_keypair(&self, keypair: &Keypair) -> Result<(), Error> {
        std::fs::create_dir_all(&self.dir)
            .map_err(|e| Error::Storage(format!("failed to create keystore dir: {}", e)))?;
        let path = self.keypair_path();
        let data = keypair.serialize();
        self.write_encrypted(&path, &data)
    }

    pub fn load_keypair(&self) -> Result<Option<Keypair>, Error> {
        let path = self.keypair_path();
        if !path.exists() {
            return Ok(None);
        }
        let data = self.read_encrypted(&path)?;
        Ok(Some(Keypair::deserialize(&data)?))
    }

    pub fn save_user_id(&self, user_id: &str) -> Result<(), Error> {
        let path = self.user_id_path();
        std::fs::write(&path, user_id)
            .map_err(|e| Error::Storage(format!("failed to write user_id: {}", e)))
    }

    pub fn load_user_id(&self) -> Result<Option<String>, Error> {
        let path = self.user_id_path();
        if !path.exists() {
            return Ok(None);
        }
        let s = std::fs::read_to_string(&path)
            .map_err(|e| Error::Storage(format!("failed to read user_id: {}", e)))?;
        Ok(Some(s))
    }

    pub fn save_nickname(&self, nickname: &str) -> Result<(), Error> {
        let path = self.nickname_path();
        std::fs::write(&path, nickname)
            .map_err(|e| Error::Storage(format!("failed to write nickname: {}", e)))
    }

    pub fn load_nickname(&self) -> Result<Option<String>, Error> {
        let path = self.nickname_path();
        if !path.exists() {
            return Ok(None);
        }
        let s = std::fs::read_to_string(&path)
            .map_err(|e| Error::Storage(format!("failed to read nickname: {}", e)))?;
        Ok(Some(s))
    }

    pub fn save_device_info(&self, device_info: &crate::identity::device::DeviceInfo) -> Result<(), Error> {
        let path = self.device_info_path();
        let json = serde_json::to_string(device_info)
            .map_err(|e| Error::Storage(format!("failed to serialize device info: {}", e)))?;
        std::fs::write(&path, json)
            .map_err(|e| Error::Storage(format!("failed to write device info: {}", e)))
    }

    pub fn load_device_info(&self) -> Result<Option<crate::identity::device::DeviceInfo>, Error> {
        let path = self.device_info_path();
        if !path.exists() {
            return Ok(None);
        }
        let json = std::fs::read_to_string(&path)
            .map_err(|e| Error::Storage(format!("failed to read device info: {}", e)))?;
        let info = serde_json::from_str(&json)
            .map_err(|e| Error::Storage(format!("failed to parse device info: {}", e)))?;
        Ok(Some(info))
    }

    fn keypair_path(&self) -> std::path::PathBuf {
        self.dir.join("identity.key")
    }

    fn user_id_path(&self) -> std::path::PathBuf {
        self.dir.join("user_id")
    }

    fn nickname_path(&self) -> std::path::PathBuf {
        self.dir.join("nickname")
    }

    fn device_info_path(&self) -> std::path::PathBuf {
        self.dir.join("device_info.json")
    }

    #[cfg(target_os = "macos")]
    fn write_encrypted(&self, path: &Path, data: &[u8]) -> Result<(), Error> {
        std::fs::write(path, data)
            .map_err(|e| Error::Storage(format!("failed to write key: {}", e)))
    }

    #[cfg(target_os = "macos")]
    fn read_encrypted(&self, path: &Path) -> Result<Vec<u8>, Error> {
        std::fs::read(path)
            .map_err(|e| Error::Storage(format!("failed to read key: {}", e)))
    }

    #[cfg(target_os = "windows")]
    fn write_encrypted(&self, path: &Path, data: &[u8]) -> Result<(), Error> {
        std::fs::write(path, data)
            .map_err(|e| Error::Storage(format!("failed to write key: {}", e)))
    }

    #[cfg(target_os = "windows")]
    fn read_encrypted(&self, path: &Path) -> Result<Vec<u8>, Error> {
        std::fs::read(path)
            .map_err(|e| Error::Storage(format!("failed to read key: {}", e)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn test_save_and_load_keypair() {
        let dir = TempDir::new().unwrap();
        let store = KeyStore::new(dir.path());
        let kp = Keypair::generate();

        store.save_keypair(&kp).unwrap();
        let loaded = store.load_keypair().unwrap().unwrap();
        assert_eq!(kp.public_key(), loaded.public_key());
    }

    #[test]
    fn test_load_nonexistent_keypair() {
        let dir = TempDir::new().unwrap();
        let store = KeyStore::new(dir.path());
        assert!(store.load_keypair().unwrap().is_none());
    }

    #[test]
    fn test_save_and_load_user_id() {
        let dir = TempDir::new().unwrap();
        let store = KeyStore::new(dir.path());

        assert!(store.load_user_id().unwrap().is_none());
        store.save_user_id("test-user-123").unwrap();
        assert_eq!(store.load_user_id().unwrap().unwrap(), "test-user-123");
    }

    #[test]
    fn test_save_and_load_nickname() {
        let dir = TempDir::new().unwrap();
        let store = KeyStore::new(dir.path());

        store.save_nickname("Alice").unwrap();
        assert_eq!(store.load_nickname().unwrap().unwrap(), "Alice");
    }
}
