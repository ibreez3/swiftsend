use std::sync::Arc;
use tokio::sync::Mutex;
use tonic::{Request, Response, Status};
use swiftsend_proto::signaling::*;
use swiftsend_proto::signaling::directory_server::Directory;

use crate::directory::registry::Registry;
use crate::directory::auth::AuthService;
use crate::directory::presence::PresenceService;
use crate::directory::trace::TraceService;

pub struct DirectoryService {
    registry: Arc<Registry>,
    auth: Arc<AuthService>,
    presence: Arc<PresenceService>,
    trace: Arc<TraceService>,
    pending_transfers: Arc<Mutex<std::collections::HashMap<String, TransferRequest>>>,
}

impl DirectoryService {
    pub fn new(
        registry: Registry,
        auth: AuthService,
        presence: PresenceService,
        trace: TraceService,
    ) -> Self {
        Self {
            registry: Arc::new(registry),
            auth: Arc::new(auth),
            presence: Arc::new(presence),
            trace: Arc::new(trace),
            pending_transfers: Arc::new(Mutex::new(std::collections::HashMap::new())),
        }
    }
}

#[tonic::async_trait]
impl Directory for DirectoryService {
    async fn register(
        &self,
        request: Request<RegisterRequest>,
    ) -> Result<Response<RegisterResponse>, Status> {
        let req = request.into_inner();
        let (user_id, is_new) = self.registry
            .register_or_update(&req.public_key, &req.mac_address, &req.nickname, &req.device_name)
            .await
            .map_err(|e| Status::internal(e.to_string()))?;

        tracing::info!(user_id = %user_id, is_new = is_new, "user registered");

        Ok(Response::new(RegisterResponse { user_id, is_new }))
    }

    async fn heartbeat(
        &self,
        request: Request<HeartbeatRequest>,
    ) -> Result<Response<HeartbeatResponse>, Status> {
        let req = request.into_inner();
        self.registry
            .update_presence(&req.user_id, &req.device_name, &req.candidates)
            .await
            .map_err(|e| Status::internal(e.to_string()))?;

        Ok(Response::new(HeartbeatResponse { ok: true }))
    }

    async fn list_online_peers(
        &self,
        _request: Request<ListPeersRequest>,
    ) -> Result<Response<ListPeersResponse>, Status> {
        let peers = self.registry.list_online_peers().await
            .map_err(|e| Status::internal(e.to_string()))?;
        Ok(Response::new(ListPeersResponse { peers }))
    }

    async fn request_transfer(
        &self,
        request: Request<TransferRequest>,
    ) -> Result<Response<TransferResponse>, Status> {
        let req = request.into_inner();

        let transfer_id = uuid::Uuid::new_v4().to_string();
        let auth_token = self.auth.generate_token(
            &transfer_id, &req.from_user_id, &req.to_user_id, 300, "p2p",
        );

        self.trace.create_transfer(
            &transfer_id, &req.from_user_id, &req.to_user_id,
            req.file_count, req.file_size,
        ).await.map_err(|e| Status::internal(e))?;

        self.pending_transfers.lock().await
            .insert(transfer_id.clone(), req.clone());

        let peer_candidates = self.registry.list_online_peers().await
            .map_err(|e| Status::internal(e.to_string()))?
            .into_iter()
            .find(|p| p.user_id == req.to_user_id)
            .map(|p| p.candidates)
            .unwrap_or_default();

        self.presence.notify(&req.to_user_id, PeerEvent {
            event: Some(peer_event::Event::TransferIncoming(TransferIncomingEvent {
                transfer_id: transfer_id.clone(),
                from_user_id: req.from_user_id.clone(),
                from_nickname: String::new(),
                file_name: req.file_name.clone(),
                file_size: req.file_size,
                file_count: req.file_count,
                is_archive: req.is_archive,
            })),
        }).await;

        tracing::info!(transfer_id = %transfer_id, "transfer requested");

        Ok(Response::new(TransferResponse {
            transfer_id,
            auth_token,
            peer_candidates,
            relay_addr: "127.0.0.1:4434".to_string(),
        }))
    }

    async fn report_transfer_result(
        &self,
        request: Request<TransferResultRequest>,
    ) -> Result<Response<TransferResultResponse>, Status> {
        let req = request.into_inner();
        self.trace.update_status(
            &req.transfer_id,
            &req.status,
            if req.fail_reason.is_empty() { None } else { Some(req.fail_reason.as_str()) },
            Some(&req.mode),
        ).await.map_err(|e| Status::internal(e))?;

        tracing::info!(
            transfer_id = %req.transfer_id,
            status = %req.status,
            mode = %req.mode,
            "transfer result reported"
        );

        Ok(Response::new(TransferResultResponse { ok: true }))
    }

    type SubscribeEventsStream = futures::stream::BoxStream<'static, Result<PeerEvent, Status>>;

    async fn subscribe_events(
        &self,
        request: Request<SubscribeRequest>,
    ) -> Result<Response<Self::SubscribeEventsStream>, Status> {
        let req = request.into_inner();
        let mut receiver = self.presence.subscribe(&req.user_id).await;

        let stream = async_stream::stream! {
            loop {
                match receiver.recv().await {
                    Ok(event) => yield Ok(event),
                    Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                    Err(_) => break,
                }
            }
        };

        Ok(Response::new(Box::pin(stream)))
    }
}
