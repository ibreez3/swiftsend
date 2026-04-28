use crate::error::Error;
use swiftsend_proto::signaling::directory_client::DirectoryClient;
use swiftsend_proto::signaling::*;
use tonic::transport::Channel;

pub struct SignalingClient {
    inner: DirectoryClient<Channel>,
    user_id: String,
}

impl SignalingClient {
    pub async fn connect(server_addr: &str) -> Result<Self, Error> {
        let channel = Channel::from_shared(server_addr.to_string())
            .map_err(|e| Error::Signaling(format!("invalid addr: {}", e)))?
            .connect()
            .await
            .map_err(|e| Error::Signaling(format!("connect: {}", e)))?;
        let inner = DirectoryClient::new(channel);
        Ok(Self {
            inner,
            user_id: String::new(),
        })
    }

    pub async fn register(
        &mut self,
        public_key: &[u8],
        mac_address: &str,
        nickname: &str,
        device_name: &str,
    ) -> Result<String, Error> {
        let req = tonic::Request::new(RegisterRequest {
            public_key: public_key.to_vec(),
            mac_address: mac_address.to_string(),
            nickname: nickname.to_string(),
            device_name: device_name.to_string(),
        });
        let resp = self.inner.register(req).await
            .map_err(|e| Error::Signaling(format!("register: {}", e)))?;
        let user_id = resp.into_inner().user_id;
        self.user_id = user_id.clone();
        Ok(user_id)
    }

    pub async fn heartbeat(&mut self, candidates: Vec<Candidate>) -> Result<(), Error> {
        let req = tonic::Request::new(HeartbeatRequest {
            user_id: self.user_id.clone(),
            candidates,
            device_name: String::new(),
        });
        self.inner.heartbeat(req).await
            .map_err(|e| Error::Signaling(format!("heartbeat: {}", e)))?;
        Ok(())
    }

    pub async fn list_online_peers(&mut self) -> Result<Vec<PeerInfo>, Error> {
        let req = tonic::Request::new(ListPeersRequest {});
        let resp = self.inner.list_online_peers(req).await
            .map_err(|e| Error::Signaling(format!("list peers: {}", e)))?;
        Ok(resp.into_inner().peers)
    }

    pub async fn request_transfer(
        &mut self,
        to_user_id: &str,
        file_name: &str,
        file_size: u64,
        file_count: u32,
        file_sha256: &str,
        is_archive: bool,
    ) -> Result<TransferResponse, Error> {
        let req = tonic::Request::new(TransferRequest {
            from_user_id: self.user_id.clone(),
            to_user_id: to_user_id.to_string(),
            file_name: file_name.to_string(),
            file_size,
            file_count,
            file_sha256: file_sha256.to_string(),
            is_archive,
        });
        let resp = self.inner.request_transfer(req).await
            .map_err(|e| Error::Signaling(format!("request transfer: {}", e)))?;
        Ok(resp.into_inner())
    }

    pub async fn report_transfer_result(
        &mut self,
        transfer_id: &str,
        status: &str,
        fail_reason: &str,
        mode: &str,
        bytes_transferred: u64,
    ) -> Result<(), Error> {
        let req = tonic::Request::new(TransferResultRequest {
            transfer_id: transfer_id.to_string(),
            user_id: self.user_id.clone(),
            status: status.to_string(),
            fail_reason: fail_reason.to_string(),
            mode: mode.to_string(),
            bytes_transferred,
        });
        self.inner.report_transfer_result(req).await
            .map_err(|e| Error::Signaling(format!("report result: {}", e)))?;
        Ok(())
    }

    pub fn user_id(&self) -> &str {
        &self.user_id
    }

    pub fn set_user_id(&mut self, user_id: String) {
        self.user_id = user_id;
    }
}
