use crate::error::Error;
use quinn::{Endpoint, Connection};
use std::net::SocketAddr;
use std::time::Duration;

pub struct RelayConnector {
    relay_addr: SocketAddr,
    auth_timeout: Duration,
}

impl RelayConnector {
    pub fn new(relay_addr: SocketAddr) -> Self {
        Self {
            relay_addr,
            auth_timeout: Duration::from_secs(10),
        }
    }

    pub async fn connect_relay(
        &self,
        endpoint: &Endpoint,
        transfer_id: &str,
        auth_token: &str,
    ) -> Result<Connection, Error> {
        let connecting = endpoint.connect(self.relay_addr, "swiftsend")
            .map_err(|e| Error::Transport(format!("relay connect error: {}", e)))?;
        let conn = tokio::time::timeout(self.auth_timeout, connecting)
            .await
            .map_err(|_| Error::Transport("relay connection timeout".into()))?
            .map_err(|e| Error::Transport(format!("relay connection failed: {}", e)))?;

        self.authenticate(&conn, transfer_id, auth_token).await?;
        Ok(conn)
    }

    async fn authenticate(
        &self,
        conn: &Connection,
        transfer_id: &str,
        auth_token: &str,
    ) -> Result<(), Error> {
        let mut stream = conn.open_uni().await
            .map_err(|e| Error::Transport(format!("open auth stream: {}", e)))?;

        let auth_msg = RelayAuthMessage {
            transfer_id: transfer_id.to_string(),
            auth_token: auth_token.to_string(),
        };
        let json = serde_json::to_vec(&auth_msg)
            .map_err(|e| Error::Serialization(e.to_string()))?;

        let len = (json.len() as u32).to_le_bytes();
        use tokio::io::AsyncWriteExt;
        stream.write_all(&len).await
            .map_err(|e| Error::Transport(format!("write auth length: {}", e)))?;
        stream.write_all(&json).await
            .map_err(|e| Error::Transport(format!("write auth payload: {}", e)))?;
        stream.shutdown()
            .await
            .map_err(|e| Error::Transport(format!("shutdown auth stream: {}", e)))?;

        Ok(())
    }
}

#[derive(serde::Serialize, serde::Deserialize)]
struct RelayAuthMessage {
    transfer_id: String,
    auth_token: String,
}
