use crate::error::Error;
use sha2::{Sha256, Digest};
use std::path::Path;
use tokio::io::AsyncReadExt;

pub fn compute_sha256(data: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(data);
    hex::encode(hasher.finalize())
}

pub async fn compute_file_sha256(path: &Path) -> Result<String, Error> {
    let mut file = tokio::fs::File::open(path).await
        .map_err(|e| Error::Io(e))?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 8192];
    loop {
        let n = file.read(&mut buf).await
            .map_err(|e| Error::Io(e))?;
        if n == 0 { break; }
        hasher.update(&buf[..n]);
    }
    Ok(hex::encode(hasher.finalize()))
}

pub fn verify_sha256(data: &[u8], expected: &str) -> bool {
    compute_sha256(data) == expected
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::NamedTempFile;

    #[test]
    fn test_compute_sha256() {
        let hash = compute_sha256(b"hello");
        assert_eq!(hash.len(), 64);
    }

    #[test]
    fn test_verify_sha256() {
        let hash = compute_sha256(b"hello");
        assert!(verify_sha256(b"hello", &hash));
        assert!(!verify_sha256(b"world", &hash));
    }

    #[tokio::test]
    async fn test_compute_file_sha256() {
        let mut f = NamedTempFile::new().unwrap();
        f.write_all(b"test content for sha256").unwrap();
        let hash = compute_file_sha256(f.path()).await.unwrap();
        assert_eq!(hash.len(), 64);

        let expected = compute_sha256(b"test content for sha256");
        assert_eq!(hash, expected);
    }
}
