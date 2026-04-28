use crate::error::Error;
use std::path::Path;

pub struct PackResult {
    pub archive_path: std::path::PathBuf,
    pub sha256: String,
    pub size: u64,
}

pub async fn pack_directory(source_dir: &Path, output_path: &Path) -> Result<PackResult, Error> {
    let file = std::fs::File::create(output_path)
        .map_err(|e| Error::Protocol(format!("create archive: {}", e)))?;
    let mut zip = zip::ZipWriter::new(file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Stored);

    pack_recursive(source_dir, source_dir, &mut zip, &options)?;

    zip.finish()
        .map_err(|e| Error::Protocol(format!("finalize archive: {}", e)))?;

    let sha256 = crate::protocol::checksum::compute_file_sha256(output_path).await?;
    let metadata = std::fs::metadata(output_path)
        .map_err(|e| Error::Protocol(format!("read archive metadata: {}", e)))?;

    Ok(PackResult {
        archive_path: output_path.to_path_buf(),
        sha256,
        size: metadata.len(),
    })
}

fn pack_recursive(
    base: &Path,
    current: &Path,
    zip: &mut zip::ZipWriter<std::fs::File>,
    options: &zip::write::SimpleFileOptions,
) -> Result<(), Error> {
    let entries = std::fs::read_dir(current)
        .map_err(|e| Error::Protocol(format!("read dir: {}", e)))?;

    for entry in entries {
        let entry = entry.map_err(|e| Error::Protocol(format!("read entry: {}", e)))?;
        let path = entry.path();
        let name = path.strip_prefix(base)
            .map_err(|e| Error::Protocol(format!("strip prefix: {}", e)))?
            .to_string_lossy()
            .to_string();

        if path.is_dir() {
            zip.add_directory(&format!("{}/", name), *options)
                .map_err(|e| Error::Protocol(format!("add dir to zip: {}", e)))?;
            pack_recursive(base, &path, zip, options)?;
        } else {
            zip.start_file(&name, *options)
                .map_err(|e| Error::Protocol(format!("start file in zip: {}", e)))?;
            let data = std::fs::read(&path)
                .map_err(|e| Error::Protocol(format!("read file for zip: {}", e)))?;
            std::io::Write::write_all(zip, &data)
                .map_err(|e| Error::Protocol(format!("write file to zip: {}", e)))?;
        }
    }
    Ok(())
}

pub async fn unpack_archive(archive_path: &Path, output_dir: &Path) -> Result<(), Error> {
    let file = std::fs::File::open(archive_path)
        .map_err(|e| Error::Protocol(format!("open archive: {}", e)))?;
    let mut archive = zip::ZipArchive::new(file)
        .map_err(|e| Error::Protocol(format!("open zip: {}", e)))?;

    std::fs::create_dir_all(output_dir)
        .map_err(|e| Error::Protocol(format!("create output dir: {}", e)))?;

    for i in 0..archive.len() {
        let mut entry = archive.by_index(i)
            .map_err(|e| Error::Protocol(format!("get zip entry {}: {}", i, e)))?;
        let outpath = match entry.enclosed_name() {
            Some(path) => output_dir.join(path),
            None => continue,
        };

        if entry.is_dir() {
            std::fs::create_dir_all(&outpath)
                .map_err(|e| Error::Protocol(format!("create dir: {}", e)))?;
        } else {
            if let Some(p) = outpath.parent() {
                std::fs::create_dir_all(p)
                    .map_err(|e| Error::Protocol(format!("create parent dir: {}", e)))?;
            }
            let mut outfile = std::fs::File::create(&outpath)
                .map_err(|e| Error::Protocol(format!("create file: {}", e)))?;
            std::io::copy(&mut entry, &mut outfile)
                .map_err(|e| Error::Protocol(format!("extract file: {}", e)))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[tokio::test]
    async fn test_pack_and_unpack_directory() {
        let src_dir = TempDir::new().unwrap();
        std::fs::write(src_dir.path().join("hello.txt"), b"hello world").unwrap();
        std::fs::create_dir(src_dir.path().join("subdir")).unwrap();
        std::fs::write(src_dir.path().join("subdir/nested.txt"), b"nested content").unwrap();

        let out_dir = TempDir::new().unwrap();
        let archive_path = out_dir.path().join("test.zip");

        let result = pack_directory(src_dir.path(), &archive_path).await.unwrap();
        assert!(archive_path.exists());
        assert!(!result.sha256.is_empty());
        assert!(result.size > 0);

        let unpack_dir = TempDir::new().unwrap();
        unpack_archive(&archive_path, unpack_dir.path()).await.unwrap();

        let content = std::fs::read_to_string(unpack_dir.path().join("hello.txt")).unwrap();
        assert_eq!(content, "hello world");

        let nested = std::fs::read_to_string(unpack_dir.path().join("subdir/nested.txt")).unwrap();
        assert_eq!(nested, "nested content");
    }
}
