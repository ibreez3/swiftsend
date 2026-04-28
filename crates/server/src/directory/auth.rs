use ed25519_dalek::{SigningKey, Signer, Verifier, Signature};
use rand::rngs::OsRng;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthToken {
    pub transfer_id: String,
    pub from_user_id: String,
    pub to_user_id: String,
    pub expires_at: u64,
    pub mode: String,
}

pub struct AuthService {
    signing_key: Arc<SigningKey>,
}

impl AuthService {
    pub fn new() -> Self {
        let signing_key = SigningKey::generate(&mut OsRng);
        Self {
            signing_key: Arc::new(signing_key),
        }
    }

    pub fn public_key(&self) -> [u8; 32] {
        self.signing_key.verifying_key().to_bytes()
    }

    pub fn generate_token(
        &self,
        transfer_id: &str,
        from_user_id: &str,
        to_user_id: &str,
        ttl_secs: u64,
        mode: &str,
    ) -> String {
        let token = AuthToken {
            transfer_id: transfer_id.to_string(),
            from_user_id: from_user_id.to_string(),
            to_user_id: to_user_id.to_string(),
            expires_at: now_secs() + ttl_secs,
            mode: mode.to_string(),
        };
        let json = serde_json::to_vec(&token).unwrap();
        let signature = self.signing_key.sign(&json);
        let mut result = Vec::new();
        result.extend_from_slice(&json);
        result.extend_from_slice(&signature.to_bytes());
        base64_encode(&result)
    }

    pub fn verify_token(&self, encoded: &str) -> Result<AuthToken, String> {
        let data = base64_decode(encoded).map_err(|e| format!("base64 decode: {}", e))?;
        if data.len() < 64 {
            return Err("token too short".into());
        }
        let json_len = data.len() - 64;
        let json = &data[..json_len];
        let sig_bytes: [u8; 64] = data[json_len..].try_into()
            .map_err(|_| "invalid signature length")?;
        let signature = Signature::from_bytes(&sig_bytes);

        self.signing_key.verifying_key()
            .verify(json, &signature)
            .map_err(|e| format!("signature verification: {}", e))?;

        let token: AuthToken = serde_json::from_slice(json)
            .map_err(|e| format!("parse token: {}", e))?;

        if token.expires_at < now_secs() {
            return Err("token expired".into());
        }

        Ok(token)
    }
}

fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn base64_encode(data: &[u8]) -> String {
    use base64::Engine;
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(data)
}

fn base64_decode(s: &str) -> Result<Vec<u8>, String> {
    use base64::Engine;
    base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(s)
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_generate_and_verify_token() {
        let auth = AuthService::new();
        let token = auth.generate_token("t1", "user_a", "user_b", 300, "p2p");
        let decoded = auth.verify_token(&token).unwrap();
        assert_eq!(decoded.transfer_id, "t1");
        assert_eq!(decoded.from_user_id, "user_a");
        assert_eq!(decoded.to_user_id, "user_b");
        assert_eq!(decoded.mode, "p2p");
    }

    #[test]
    fn test_expired_token() {
        let auth = AuthService::new();
        let token = auth.generate_token("t1", "a", "b", 1, "p2p");
        std::thread::sleep(std::time::Duration::from_secs(2));
        assert!(auth.verify_token(&token).is_err());
    }

    #[test]
    fn test_tampered_token() {
        let auth = AuthService::new();
        let token = auth.generate_token("t1", "a", "b", 300, "p2p");
        let mut bytes: Vec<u8> = token.bytes().collect();
        let mid = bytes.len() / 2;
        bytes[mid] = bytes[mid].wrapping_add(1);
        let tampered = String::from_utf8(bytes).unwrap();
        assert!(auth.verify_token(&tampered).is_err());
    }
}
