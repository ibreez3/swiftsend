use crate::error::Error;
use prost::Message;

pub fn encode_handshake_request(req: &swiftsend_proto::transfer::HandshakeRequest) -> Vec<u8> {
    req.encode_to_vec()
}

pub fn decode_handshake_request(data: &[u8]) -> Result<swiftsend_proto::transfer::HandshakeRequest, Error> {
    swiftsend_proto::transfer::HandshakeRequest::decode(data)
        .map_err(|e| Error::Protocol(format!("decode handshake request: {}", e)))
}

pub fn encode_handshake_response(resp: &swiftsend_proto::transfer::HandshakeResponse) -> Vec<u8> {
    resp.encode_to_vec()
}

pub fn decode_handshake_response(data: &[u8]) -> Result<swiftsend_proto::transfer::HandshakeResponse, Error> {
    swiftsend_proto::transfer::HandshakeResponse::decode(data)
        .map_err(|e| Error::Protocol(format!("decode handshake response: {}", e)))
}

pub fn build_handshake_request(
    transfer_id: &str,
    auth_token: &str,
    from_user_id: &str,
    file_name: &str,
    file_size: u64,
    file_sha256: &str,
    is_archive: bool,
    chunk_size: u32,
) -> swiftsend_proto::transfer::HandshakeRequest {
    swiftsend_proto::transfer::HandshakeRequest {
        transfer_id: transfer_id.to_string(),
        auth_token: auth_token.to_string(),
        from_user_id: from_user_id.to_string(),
        file_info: Some(swiftsend_proto::transfer::FileInfo {
            name: file_name.to_string(),
            size: file_size,
            mtime: 0,
            sha256: file_sha256.to_string(),
            is_archive,
        }),
        config: Some(swiftsend_proto::transfer::TransferConfig {
            chunk_size,
            max_concurrent_streams: 4,
        }),
    }
}

pub fn build_accept_response(chunk_size: u32) -> swiftsend_proto::transfer::HandshakeResponse {
    swiftsend_proto::transfer::HandshakeResponse {
        accept: true,
        reject_reason: String::new(),
        config: Some(swiftsend_proto::transfer::TransferConfig {
            chunk_size,
            max_concurrent_streams: 4,
        }),
    }
}

pub fn build_reject_response(reason: &str) -> swiftsend_proto::transfer::HandshakeResponse {
    swiftsend_proto::transfer::HandshakeResponse {
        accept: false,
        reject_reason: reason.to_string(),
        config: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_encode_decode_handshake_request() {
        let req = build_handshake_request(
            "t1", "token1", "user1", "test.txt", 1024, "abc123", false, 4194304,
        );
        let encoded = encode_handshake_request(&req);
        let decoded = decode_handshake_request(&encoded).unwrap();
        assert_eq!(decoded.transfer_id, "t1");
        assert_eq!(decoded.auth_token, "token1");
        assert_eq!(decoded.file_info.unwrap().name, "test.txt");
    }

    #[test]
    fn test_encode_decode_accept_response() {
        let resp = build_accept_response(4194304);
        let encoded = encode_handshake_response(&resp);
        let decoded = decode_handshake_response(&encoded).unwrap();
        assert!(decoded.accept);
    }

    #[test]
    fn test_reject_response() {
        let resp = build_reject_response("disk full");
        let encoded = encode_handshake_response(&resp);
        let decoded = decode_handshake_response(&encoded).unwrap();
        assert!(!decoded.accept);
        assert_eq!(decoded.reject_reason, "disk full");
    }
}
