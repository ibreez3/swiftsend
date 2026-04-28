use crate::error::Error;
use crate::transport::quic::TlsConfig;
use sha2::Digest;
use std::path::Path;

pub struct CertificateStore {
    dir: std::path::PathBuf,
}

impl CertificateStore {
    pub fn new(dir: &Path) -> Self {
        Self { dir: dir.to_path_buf() }
    }

    pub fn default_dir() -> std::path::PathBuf {
        crate::identity::keystore::KeyStore::default_dir()
    }

    pub fn load_or_generate(&self) -> Result<TlsConfig, Error> {
        std::fs::create_dir_all(&self.dir)
            .map_err(|e| Error::Storage(format!("create cert dir: {}", e)))?;

        let cert_path = self.dir.join("server.der");
        let key_path = self.dir.join("key.der");

        if cert_path.exists() && key_path.exists() {
            let cert_bytes = std::fs::read(&cert_path)
                .map_err(|e| Error::Storage(format!("read cert: {}", e)))?;
            let key_bytes = std::fs::read(&key_path)
                .map_err(|e| Error::Storage(format!("read key: {}", e)))?;

            use rustls::pki_types::{CertificateDer, PrivatePkcs8KeyDer, PrivateKeyDer};
            let cert = CertificateDer::from(cert_bytes);
            let key = PrivateKeyDer::from(PrivatePkcs8KeyDer::from(key_bytes));
            Ok(TlsConfig { cert, key })
        } else {
            let tls = TlsConfig::generate_self_signed()?;
            std::fs::write(&cert_path, tls.cert.as_ref())
                .map_err(|e| Error::Storage(format!("write cert: {}", e)))?;
            if let rustls::pki_types::PrivateKeyDer::Pkcs8(pkcs8) = &tls.key {
                std::fs::write(&key_path, pkcs8.secret_pkcs8_der())
                    .map_err(|e| Error::Storage(format!("write key: {}", e)))?;
            }
            Ok(tls)
        }
    }

    pub fn pin_certificate(&self, cert: &[u8]) -> Result<(), Error> {
        let pin_path = self.dir.join("server.pin");
        let mut hasher = sha2::Sha256::new();
        hasher.update(cert);
        let hash = hex::encode(hasher.finalize());
        std::fs::write(&pin_path, hash)
            .map_err(|e| Error::Storage(format!("write pin: {}", e)))?;
        Ok(())
    }

    pub fn verify_pin(&self, cert: &[u8]) -> Result<bool, Error> {
        let pin_path = self.dir.join("server.pin");
        if !pin_path.exists() {
            return Ok(true);
        }
        let stored = std::fs::read_to_string(&pin_path)
            .map_err(|e| Error::Storage(format!("read pin: {}", e)))?;
        let mut hasher = sha2::Sha256::new();
        hasher.update(cert);
        let hash = hex::encode(hasher.finalize());
        Ok(stored == hash)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn test_load_or_generate_creates_new() {
        let dir = TempDir::new().unwrap();
        let store = CertificateStore::new(dir.path());
        let tls = store.load_or_generate().unwrap();
        assert!(!tls.cert.as_ref().is_empty());
    }

    #[test]
    fn test_load_or_generate_reuses_existing() {
        let dir = TempDir::new().unwrap();
        let store = CertificateStore::new(dir.path());
        let tls1 = store.load_or_generate().unwrap();
        let tls2 = store.load_or_generate().unwrap();
        assert_eq!(tls1.cert.as_ref(), tls2.cert.as_ref());
    }

    #[test]
    fn test_pin_certificate() {
        let dir = TempDir::new().unwrap();
        let store = CertificateStore::new(dir.path());
        let cert = b"fake-cert-bytes";
        store.pin_certificate(cert).unwrap();
        assert!(store.verify_pin(cert).unwrap());
        assert!(!store.verify_pin(b"other-bytes").unwrap());
    }
}
