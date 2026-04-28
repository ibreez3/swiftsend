use sha2::{Sha256, Digest};

pub fn generate_user_id(public_key: &[u8; 32], mac_address: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(public_key);
    hasher.update(mac_address.as_bytes());
    let hash = hasher.finalize();
    hex::encode(&hash[..16])
}

pub fn build_registration_request(
    public_key: &[u8; 32],
    mac_address: &str,
    nickname: &str,
    device_name: &str,
) -> swiftsend_proto::signaling::RegisterRequest {
    swiftsend_proto::signaling::RegisterRequest {
        public_key: public_key.to_vec(),
        mac_address: mac_address.to_string(),
        nickname: nickname.to_string(),
        device_name: device_name.to_string(),
    }
}

pub struct Identity {
    pub user_id: String,
    pub public_key: [u8; 32],
    pub mac_address: String,
    pub nickname: String,
    pub device_name: String,
}

impl Identity {
    pub fn new(
        public_key: &[u8; 32],
        mac_address: &str,
        nickname: &str,
        device_name: &str,
    ) -> Self {
        let user_id = generate_user_id(public_key, mac_address);
        Self {
            user_id,
            public_key: *public_key,
            mac_address: mac_address.to_string(),
            nickname: nickname.to_string(),
            device_name: device_name.to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_generate_user_id_deterministic() {
        let pk = [42u8; 32];
        let mac = "aa:bb:cc:dd:ee:ff";
        let id1 = generate_user_id(&pk, mac);
        let id2 = generate_user_id(&pk, mac);
        assert_eq!(id1, id2);
        assert_eq!(id1.len(), 32);
    }

    #[test]
    fn test_generate_user_id_diff_keys() {
        let mac = "aa:bb:cc:dd:ee:ff";
        let id1 = generate_user_id(&[1u8; 32], mac);
        let id2 = generate_user_id(&[2u8; 32], mac);
        assert_ne!(id1, id2);
    }

    #[test]
    fn test_generate_user_id_diff_mac() {
        let pk = [42u8; 32];
        let id1 = generate_user_id(&pk, "aa:bb:cc:dd:ee:ff");
        let id2 = generate_user_id(&pk, "11:22:33:44:55:66");
        assert_ne!(id1, id2);
    }

    #[test]
    fn test_identity_new() {
        let identity = Identity::new(&[99u8; 32], "aa:bb:cc:dd:ee:ff", "Alice", "MacBook");
        assert_eq!(identity.nickname, "Alice");
        assert_eq!(identity.device_name, "MacBook");
        assert_eq!(identity.mac_address, "aa:bb:cc:dd:ee:ff");
        assert!(!identity.user_id.is_empty());
    }

    #[test]
    fn test_build_registration_request() {
        let pk = [42u8; 32];
        let req = build_registration_request(&pk, "aa:bb:cc:dd:ee:ff", "Bob", "ThinkPad");
        assert_eq!(req.public_key, pk.to_vec());
        assert_eq!(req.mac_address, "aa:bb:cc:dd:ee:ff");
        assert_eq!(req.nickname, "Bob");
        assert_eq!(req.device_name, "ThinkPad");
    }
}
