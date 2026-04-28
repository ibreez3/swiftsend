use crate::error::Error;
use prost::Message;
use std::io::{Read, Write};

pub const DEFAULT_CHUNK_SIZE: u32 = 4 * 1024 * 1024;

#[derive(Debug, Clone)]
pub struct ChunkTracker {
    pub total_chunks: u32,
    pub received: Vec<bool>,
}

impl ChunkTracker {
    pub fn new(total_size: u64, chunk_size: u32) -> Self {
        let chunk_size = chunk_size as u64;
        let total_chunks = ((total_size + chunk_size - 1) / chunk_size) as u32;
        Self {
            total_chunks,
            received: vec![false; total_chunks as usize],
        }
    }

    pub fn mark_received(&mut self, index: u32) {
        if (index as usize) < self.received.len() {
            self.received[index as usize] = true;
        }
    }

    pub fn is_received(&self, index: u32) -> bool {
        self.received.get(index as usize).copied().unwrap_or(false)
    }

    pub fn missing_chunks(&self) -> Vec<u32> {
        self.received
            .iter()
            .enumerate()
            .filter(|(_, &r)| !r)
            .map(|(i, _)| i as u32)
            .collect()
    }

    pub fn is_complete(&self) -> bool {
        self.received.iter().all(|&r| r)
    }

    pub fn progress(&self) -> f64 {
        if self.received.is_empty() {
            return 1.0;
        }
        let done = self.received.iter().filter(|&&r| r).count();
        done as f64 / self.received.len() as f64
    }

    pub fn serialize_bitmap(&self) -> Vec<u8> {
        let byte_len = (self.total_chunks as usize + 7) / 8;
        let mut bitmap = vec![0u8; byte_len];
        for (i, &received) in self.received.iter().enumerate() {
            if received {
                bitmap[i / 8] |= 1 << (i % 8);
            }
        }
        bitmap
    }

    pub fn deserialize_bitmap(bitmap: &[u8], total_chunks: u32) -> Self {
        let mut received = vec![false; total_chunks as usize];
        for i in 0..(total_chunks as usize) {
            if i / 8 < bitmap.len() && (bitmap[i / 8] >> (i % 8)) & 1 == 1 {
                received[i] = true;
            }
        }
        Self { total_chunks, received }
    }
}

pub fn encode_chunk_header(chunk_index: u32, offset: u64, length: u32) -> Vec<u8> {
    let header = swiftsend_proto::transfer::ChunkHeader {
        chunk_index,
        offset,
        length,
    };
    header.encode_to_vec()
}

pub fn decode_chunk_header(data: &[u8]) -> Result<swiftsend_proto::transfer::ChunkHeader, Error> {
    swiftsend_proto::transfer::ChunkHeader::decode(data)
        .map_err(|e| Error::Protocol(format!("decode chunk header: {}", e)))
}

pub fn encode_file_footer(sha256: &str, total_size: u64) -> Vec<u8> {
    let footer = swiftsend_proto::transfer::FileFooter {
        sha256: sha256.to_string(),
        total_size,
    };
    footer.encode_to_vec()
}

pub fn decode_file_footer(data: &[u8]) -> Result<swiftsend_proto::transfer::FileFooter, Error> {
    swiftsend_proto::transfer::FileFooter::decode(data)
        .map_err(|e| Error::Protocol(format!("decode file footer: {}", e)))
}

pub fn encode_control_message(msg: &swiftsend_proto::transfer::ControlMessage) -> Vec<u8> {
    msg.encode_to_vec()
}

pub fn decode_control_message(data: &[u8]) -> Result<swiftsend_proto::transfer::ControlMessage, Error> {
    swiftsend_proto::transfer::ControlMessage::decode(data)
        .map_err(|e| Error::Protocol(format!("decode control message: {}", e)))
}

pub fn write_length_delimited(writer: &mut impl Write, data: &[u8]) -> Result<(), Error> {
    let len = (data.len() as u32).to_le_bytes();
    writer.write_all(&len)
        .map_err(|e| Error::Protocol(format!("write length: {}", e)))?;
    writer.write_all(data)
        .map_err(|e| Error::Protocol(format!("write payload: {}", e)))?;
    Ok(())
}

pub fn read_length_delimited(reader: &mut impl Read, max_size: usize) -> Result<Vec<u8>, Error> {
    let mut len_buf = [0u8; 4];
    reader.read_exact(&mut len_buf)
        .map_err(|e| Error::Protocol(format!("read length: {}", e)))?;
    let len = u32::from_le_bytes(len_buf) as usize;
    if len > max_size {
        return Err(Error::Protocol(format!("message too large: {} > {}", len, max_size)));
    }
    let mut buf = vec![0u8; len];
    reader.read_exact(&mut buf)
        .map_err(|e| Error::Protocol(format!("read payload: {}", e)))?;
    Ok(buf)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_chunk_tracker_basic() {
        let mut tracker = ChunkTracker::new(10_000_000, 4_000_000);
        assert_eq!(tracker.total_chunks, 3);
        assert!(!tracker.is_complete());
        tracker.mark_received(0);
        tracker.mark_received(1);
        tracker.mark_received(2);
        assert!(tracker.is_complete());
    }

    #[test]
    fn test_chunk_tracker_missing() {
        let mut tracker = ChunkTracker::new(10_000_000, 4_000_000);
        tracker.mark_received(0);
        tracker.mark_received(2);
        assert_eq!(tracker.missing_chunks(), vec![1]);
    }

    #[test]
    fn test_chunk_tracker_progress() {
        let mut tracker = ChunkTracker::new(12_000_000, 4_000_000);
        assert_eq!(tracker.progress(), 0.0);
        tracker.mark_received(1);
        assert!((tracker.progress() - (1.0 / 3.0)).abs() < 0.01);
    }

    #[test]
    fn test_bitmap_roundtrip() {
        let mut tracker = ChunkTracker::new(12_000_000, 4_000_000);
        tracker.mark_received(0);
        tracker.mark_received(2);
        let bitmap = tracker.serialize_bitmap();
        let restored = ChunkTracker::deserialize_bitmap(&bitmap, tracker.total_chunks);
        assert!(restored.is_received(0));
        assert!(!restored.is_received(1));
        assert!(restored.is_received(2));
    }

    #[test]
    fn test_encode_decode_chunk_header() {
        let encoded = encode_chunk_header(5, 20_971_520, 4_194_304);
        let decoded = decode_chunk_header(&encoded).unwrap();
        assert_eq!(decoded.chunk_index, 5);
        assert_eq!(decoded.offset, 20_971_520);
        assert_eq!(decoded.length, 4_194_304);
    }

    #[test]
    fn test_encode_decode_file_footer() {
        let encoded = encode_file_footer("sha256hex", 12345);
        let decoded = decode_file_footer(&encoded).unwrap();
        assert_eq!(decoded.sha256, "sha256hex");
        assert_eq!(decoded.total_size, 12345);
    }

    #[test]
    fn test_length_delimited_roundtrip() {
        let mut buf = Vec::new();
        write_length_delimited(&mut buf, b"hello world").unwrap();
        let result = read_length_delimited(&mut &buf[..], 1024).unwrap();
        assert_eq!(result, b"hello world");
    }

    #[test]
    fn test_length_delimited_too_large() {
        let mut buf = Vec::new();
        write_length_delimited(&mut buf, b"hello world").unwrap();
        assert!(read_length_delimited(&mut &buf[..], 5).is_err());
    }
}
