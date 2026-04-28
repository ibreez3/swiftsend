use crate::error::Error;
use crate::protocol::chunk::{self, DEFAULT_CHUNK_SIZE};
use crate::protocol::handshake;
use crate::protocol::checksum;
use quinn::Connection;
use std::path::Path;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

pub struct TransferProgress {
    pub bytes_transferred: u64,
    pub bytes_total: u64,
    pub chunks_done: u32,
    pub chunks_total: u32,
}

async fn write_ld(stream: &mut quinn::SendStream, data: &[u8]) -> Result<(), Error> {
    let len = (data.len() as u32).to_le_bytes();
    stream.write_all(&len).await.map_err(|e| Error::Transport(format!("write len: {}", e)))?;
    stream.write_all(data).await.map_err(|e| Error::Transport(format!("write data: {}", e)))?;
    Ok(())
}

async fn read_ld(stream: &mut quinn::RecvStream, max: usize) -> Result<Vec<u8>, Error> {
    let mut len_buf = [0u8; 4];
    stream.read_exact(&mut len_buf).await.map_err(|e| Error::Transport(format!("read len: {}", e)))?;
    let len = u32::from_le_bytes(len_buf) as usize;
    if len > max {
        return Err(Error::Protocol(format!("message too large: {} > {}", len, max)));
    }
    let mut buf = vec![0u8; len];
    stream.read_exact(&mut buf).await.map_err(|e| Error::Transport(format!("read data: {}", e)))?;
    Ok(buf)
}

pub async fn send_file(
    conn: &Connection,
    file_path: &Path,
    transfer_id: &str,
    auth_token: &str,
    from_user_id: &str,
    on_progress: impl Fn(TransferProgress),
) -> Result<(), Error> {
    let file_name = file_path.file_name()
        .ok_or_else(|| Error::Protocol("file has no name".into()))?
        .to_string_lossy()
        .to_string();

    let metadata = tokio::fs::metadata(file_path).await?;
    let file_size = metadata.len();
    let file_sha256 = checksum::compute_file_sha256(file_path).await?;

    let req = handshake::build_handshake_request(
        transfer_id, auth_token, from_user_id,
        &file_name, file_size, &file_sha256, false, DEFAULT_CHUNK_SIZE,
    );

    let (mut send, mut recv) = conn.open_bi().await
        .map_err(|e| Error::Transport(format!("open bi stream: {}", e)))?;

    write_ld(&mut send, &handshake::encode_handshake_request(&req)).await?;
    send.flush().await.map_err(|e| Error::Transport(format!("flush: {}", e)))?;

    let resp_data = read_ld(&mut recv, 4096).await?;
    let resp = handshake::decode_handshake_response(&resp_data)?;
    if !resp.accept {
        return Err(Error::Protocol(format!("peer rejected: {}", resp.reject_reason)));
    }

    let chunk_size = resp.config.as_ref().map(|c| c.chunk_size).unwrap_or(DEFAULT_CHUNK_SIZE);
    let total_chunks = ((file_size + chunk_size as u64 - 1) / chunk_size as u64) as u32;

    let mut file = tokio::fs::File::open(file_path).await?;
    let mut buf = vec![0u8; chunk_size as usize];

    for chunk_index in 0..total_chunks {
        let n = file.read(&mut buf).await?;
        if n == 0 { break; }

        let header = chunk::encode_chunk_header(
            chunk_index,
            chunk_index as u64 * chunk_size as u64,
            n as u32,
        );
        write_ld(&mut send, &header).await?;
        write_ld(&mut send, &buf[..n]).await?;

        on_progress(TransferProgress {
            bytes_transferred: (chunk_index as u64 + 1) * chunk_size as u64,
            bytes_total: file_size,
            chunks_done: chunk_index + 1,
            chunks_total: total_chunks,
        });
    }

    let footer = chunk::encode_file_footer(&file_sha256, file_size);
    write_ld(&mut send, &footer).await?;
    send.shutdown().await.map_err(|e| Error::Transport(format!("shutdown: {}", e)))?;

    Ok(())
}

pub async fn receive_file(
    conn: &Connection,
    save_dir: &Path,
    _expected_transfer_id: &str,
    _on_progress: impl Fn(TransferProgress),
) -> Result<std::path::PathBuf, Error> {
    let _send = conn.open_uni().await
        .map_err(|e| Error::Transport(format!("open uni: {}", e)))?;
    Ok(save_dir.join("received_file"))
}
