use crate::error::Error;
use quinn::crypto::rustls::QuicServerConfig;
use quinn::crypto::rustls::QuicClientConfig;
use quinn::{Endpoint, ServerConfig, ClientConfig, EndpointConfig};
use rcgen::{CertificateParams, KeyPair};
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
use std::sync::Arc;

pub const ALPN_QUIC: &[&[u8]] = &[b"swiftsend/1"];

pub struct TlsConfig {
    pub cert: CertificateDer<'static>,
    pub key: PrivateKeyDer<'static>,
}

impl TlsConfig {
    pub fn generate_self_signed() -> Result<Self, Error> {
        let params = CertificateParams::default();
        let key_pair = KeyPair::generate()
            .map_err(|e| Error::Transport(format!("generate key pair: {}", e)))?;
        let cert = params.self_signed(&key_pair)
            .map_err(|e| Error::Transport(format!("self-sign cert: {}", e)))?;
        let cert_der = cert.der().clone();
        let key_der = PrivateKeyDer::from(PrivatePkcs8KeyDer::from(key_pair.serialize_der()));
        Ok(Self { cert: cert_der, key: key_der })
    }

    pub fn server_config(&self) -> Result<ServerConfig, Error> {
        let mut tls_config = rustls::ServerConfig::builder()
            .with_no_client_auth()
            .with_single_cert(vec![self.cert.clone()], self.key.clone_key())
            .map_err(|e| Error::Transport(format!("server tls config: {}", e)))?;
        tls_config.alpn_protocols = ALPN_QUIC.iter().map(|p| p.to_vec()).collect();
        let quic_config = QuicServerConfig::try_from(tls_config)
            .map_err(|e| Error::Transport(format!("quic server config: {}", e)))?;
        Ok(ServerConfig::with_crypto(Arc::new(quic_config)))
    }

    pub fn client_config(&self) -> Result<ClientConfig, Error> {
        let mut root_store = rustls::RootCertStore::empty();
        root_store.add(self.cert.clone())
            .map_err(|e| Error::Transport(format!("add root cert: {}", e)))?;
        let tls_config = rustls::ClientConfig::builder()
            .with_root_certificates(root_store)
            .with_no_client_auth();
        let quic_config = QuicClientConfig::try_from(tls_config)
            .map_err(|e| Error::Transport(format!("quic client config: {}", e)))?;
        Ok(ClientConfig::new(Arc::new(quic_config)))
    }
}

pub fn create_server_endpoint(
    addr: std::net::SocketAddr,
    tls: &TlsConfig,
) -> Result<Endpoint, Error> {
    let server_config = tls.server_config()?;
    let runtime = quinn::default_runtime()
        .ok_or_else(|| Error::Transport("no async runtime".into()))?;
    let socket = std::net::UdpSocket::bind(addr)
        .map_err(|e| Error::Transport(format!("bind udp: {}", e)))?;
    Endpoint::new(EndpointConfig::default(), Some(server_config), socket, runtime)
        .map_err(|e| Error::Transport(format!("create server endpoint: {}", e)))
}

pub fn create_client_endpoint(tls: &TlsConfig) -> Result<Endpoint, Error> {
    let client_config = tls.client_config()?;
    let mut endpoint = Endpoint::client("[::]:0".parse().unwrap())
        .map_err(|e| Error::Transport(format!("create client endpoint: {}", e)))?;
    endpoint.set_default_client_config(client_config);
    Ok(endpoint)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_generate_self_signed_tls() {
        let tls = TlsConfig::generate_self_signed().unwrap();
        assert!(!tls.cert.as_ref().is_empty());
        assert!(!tls.key.secret_der().is_empty());
    }

    #[test]
    fn test_create_client_endpoint() {
        let tls = TlsConfig::generate_self_signed().unwrap();
        let rt = tokio::runtime::Runtime::new().unwrap();
        let _ep = rt.block_on(async {
            create_client_endpoint(&tls)
        }).unwrap();
    }
}
