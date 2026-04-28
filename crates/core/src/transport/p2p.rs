use crate::transport::quic::TlsConfig;
use quinn::{Endpoint, Connection};
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

pub struct P2PConnector {
    tls: Arc<TlsConfig>,
    handshake_timeout: Duration,
    max_retries: u32,
}

#[derive(Debug, Clone)]
pub struct CandidateAddr {
    pub addr: SocketAddr,
    pub priority: i32,
    pub network_type: String,
}

#[derive(Debug, thiserror::Error)]
pub enum P2PError {
    #[error("all connection attempts failed")]
    AllAttemptsFailed,
    #[error("connection timeout")]
    Timeout,
    #[error("connection error: {0}")]
    Connection(String),
}

impl P2PConnector {
    pub fn new(tls: TlsConfig, handshake_timeout: Duration, max_retries: u32) -> Self {
        Self {
            tls: Arc::new(tls),
            handshake_timeout,
            max_retries,
        }
    }

    fn make_endpoint(&self) -> Result<Endpoint, P2PError> {
        let client_config = self.tls.client_config()
            .map_err(|e| P2PError::Connection(e.to_string()))?;
        let mut ep = Endpoint::client("[::]:0".parse().unwrap())
            .map_err(|e| P2PError::Connection(e.to_string()))?;
        ep.set_default_client_config(client_config);
        Ok(ep)
    }

    pub async fn try_connect(
        &self,
        remote_candidates: &[CandidateAddr],
    ) -> Result<Connection, P2PError> {
        let mut handles = Vec::new();

        for candidate in remote_candidates {
            for _attempt in 0..=self.max_retries {
                let ep = self.make_endpoint()?;
                let addr = candidate.addr;
                let timeout = self.handshake_timeout;
                let handle = tokio::spawn(async move {
                    let connecting = match ep.connect(addr, "swiftsend") {
                        Ok(c) => c,
                        Err(e) => return Err(format!("connect error: {}", e)),
                    };
                    match tokio::time::timeout(timeout, connecting).await {
                        Ok(Ok(conn)) => Ok(conn),
                        Ok(Err(e)) => Err(format!("handshake error: {}", e)),
                        Err(_) => Err("timeout".into()),
                    }
                });
                handles.push(handle);
            }
        }

        if handles.is_empty() {
            return Err(P2PError::AllAttemptsFailed);
        }

        for handle in handles {
            match handle.await {
                Ok(Ok(conn)) => return Ok(conn),
                Ok(Err(msg)) => tracing::debug!("p2p attempt failed: {}", msg),
                Err(_) => tracing::debug!("p2p task panicked"),
            }
        }

        Err(P2PError::AllAttemptsFailed)
    }
}
