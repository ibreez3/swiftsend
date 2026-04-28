use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::{Mutex, broadcast};
use swiftsend_proto::signaling::PeerEvent;

pub type EventSender = broadcast::Sender<PeerEvent>;
pub type EventReceiver = broadcast::Receiver<PeerEvent>;

pub struct PresenceService {
    subscribers: Arc<Mutex<HashMap<String, EventSender>>>,
}

impl PresenceService {
    pub fn new() -> Self {
        Self {
            subscribers: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    pub async fn subscribe(&self, user_id: &str) -> EventReceiver {
        let mut subs = self.subscribers.lock().await;
        let sender = subs.entry(user_id.to_string()).or_insert_with(|| {
            let (tx, _) = broadcast::channel(256);
            tx
        });
        sender.subscribe()
    }

    pub async fn notify(&self, user_id: &str, event: PeerEvent) {
        let subs = self.subscribers.lock().await;
        if let Some(sender) = subs.get(user_id) {
            let _ = sender.send(event);
        }
    }

    pub async fn cleanup_stale(&self) {
        // Called periodically; for now a no-op
        // In production, check heartbeat timestamps and remove stale entries
    }
}
