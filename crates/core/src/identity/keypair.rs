use ed25519_dalek::{SigningKey, VerifyingKey, Signer, Verifier, Signature};
use rand::rngs::OsRng;
use serde::{Deserialize, Serialize};
use crate::error::Error;

#[derive(Serialize, Deserialize)]
pub struct Keypair {
    secret_bytes: [u8; 32],
}

impl Keypair {
    pub fn generate() -> Self {
        let signing_key = SigningKey::generate(&mut OsRng);
        Self {
            secret_bytes: signing_key.to_bytes(),
        }
    }

    pub fn from_bytes(bytes: &[u8; 32]) -> Result<Self, Error> {
        let _ = SigningKey::from_bytes(bytes);
        Ok(Self { secret_bytes: *bytes })
    }

    pub fn secret_bytes(&self) -> &[u8; 32] {
        &self.secret_bytes
    }

    pub fn public_key(&self) -> [u8; 32] {
        self.signing_key().verifying_key().to_bytes()
    }

    pub fn signing_key(&self) -> SigningKey {
        SigningKey::from_bytes(&self.secret_bytes)
    }

    pub fn verifying_key(&self) -> VerifyingKey {
        self.signing_key().verifying_key()
    }

    pub fn sign(&self, message: &[u8]) -> Signature {
        self.signing_key().sign(message)
    }

    pub fn verify(public_key: &[u8; 32], message: &[u8], signature: &Signature) -> Result<(), Error> {
        let vk = VerifyingKey::from_bytes(public_key)
            .map_err(|e| Error::Crypto(e.to_string()))?;
        vk.verify(message, signature)
            .map_err(|e| Error::Crypto(e.to_string()))
    }

    pub fn serialize(&self) -> Vec<u8> {
        self.secret_bytes.to_vec()
    }

    pub fn deserialize(data: &[u8]) -> Result<Self, Error> {
        if data.len() != 32 {
            return Err(Error::Crypto("invalid keypair bytes length".into()));
        }
        let mut bytes = [0u8; 32];
        bytes.copy_from_slice(data);
        Self::from_bytes(&bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_generate_and_sign() {
        let kp = Keypair::generate();
        let msg = b"hello swiftsend";
        let sig = kp.sign(msg);
        Keypair::verify(&kp.public_key(), msg, &sig).unwrap();
    }

    #[test]
    fn test_serialize_roundtrip() {
        let kp = Keypair::generate();
        let bytes = kp.serialize();
        let kp2 = Keypair::deserialize(&bytes).unwrap();
        assert_eq!(kp.public_key(), kp2.public_key());
    }

    #[test]
    fn test_verify_fails_with_wrong_message() {
        let kp = Keypair::generate();
        let sig = kp.sign(b"message a");
        assert!(Keypair::verify(&kp.public_key(), b"message b", &sig).is_err());
    }
}
