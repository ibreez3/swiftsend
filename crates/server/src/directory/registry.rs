use rusqlite::{params, Connection, OptionalExtension};
use swiftsend_proto::signaling::Candidate;
use std::sync::Arc;
use tokio::sync::Mutex;
use crate::error::ServerError;

pub struct Registry {
    db: Arc<Mutex<Connection>>,
}

impl Registry {
    pub fn new(conn: Connection) -> Result<Self, ServerError> {
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS users (
                user_id     TEXT PRIMARY KEY,
                public_key  BLOB NOT NULL,
                mac_address TEXT NOT NULL,
                nickname    TEXT NOT NULL,
                device_name TEXT NOT NULL DEFAULT '',
                created_at  INTEGER NOT NULL DEFAULT (strftime('%s','now')),
                updated_at  INTEGER NOT NULL DEFAULT (strftime('%s','now')),
                UNIQUE(public_key, mac_address)
            );
            CREATE TABLE IF NOT EXISTS presence (
                user_id        TEXT PRIMARY KEY REFERENCES users(user_id),
                device_name    TEXT DEFAULT '',
                candidates     TEXT DEFAULT '[]',
                last_heartbeat INTEGER NOT NULL DEFAULT 0,
                status         TEXT DEFAULT 'online'
            );
            CREATE TABLE IF NOT EXISTS transfer_trace (
                transfer_id    TEXT PRIMARY KEY,
                from_user_id   TEXT NOT NULL,
                to_user_id     TEXT NOT NULL,
                file_count     INTEGER,
                total_bytes    INTEGER,
                mode           TEXT,
                status         TEXT DEFAULT 'pending',
                fail_reason    TEXT,
                created_at     INTEGER NOT NULL DEFAULT (strftime('%s','now')),
                accepted_at    INTEGER,
                started_at     INTEGER,
                completed_at   INTEGER
            );
            CREATE INDEX IF NOT EXISTS idx_trace_time ON transfer_trace(created_at);
            CREATE INDEX IF NOT EXISTS idx_trace_users ON transfer_trace(from_user_id, to_user_id);",
        ).map_err(|e| ServerError::Database(e.to_string()))?;

        Ok(Self { db: Arc::new(Mutex::new(conn)) })
    }

    pub async fn register_or_update(
        &self,
        public_key: &[u8],
        mac_address: &str,
        nickname: &str,
        device_name: &str,
    ) -> Result<(String, bool), ServerError> {
        use sha2::{Sha256, Digest};
        let mut hasher = Sha256::new();
        hasher.update(public_key);
        hasher.update(mac_address.as_bytes());
        let hash = hex::encode(&hasher.finalize()[..16]);
        let user_id = hash;

        let db = self.db.lock().await;
        let existing: Option<String> = db.query_row(
            "SELECT user_id FROM users WHERE public_key = ?1 AND mac_address = ?2",
            params![public_key, mac_address],
            |row| row.get(0),
        ).optional().map_err(|e| ServerError::Database(e.to_string()))?;

        let is_new = existing.is_none();

        if is_new {
            db.execute(
                "INSERT INTO users (user_id, public_key, mac_address, nickname, device_name) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![user_id, public_key, mac_address, nickname, device_name],
            ).map_err(|e| ServerError::Database(e.to_string()))?;
        } else {
            db.execute(
                "UPDATE users SET nickname = ?1, device_name = ?2, updated_at = strftime('%s','now') WHERE user_id = ?3",
                params![nickname, device_name, existing.as_deref().unwrap_or(&user_id)],
            ).map_err(|e| ServerError::Database(e.to_string()))?;
        }

        Ok((user_id, is_new))
    }

    pub async fn update_presence(
        &self,
        user_id: &str,
        device_name: &str,
        candidates: &[Candidate],
    ) -> Result<(), ServerError> {
        let candidates_json = serde_json::to_string(
            &candidates.iter().map(|c| serde_json::json!({
                "ip": c.ip,
                "port": c.port,
                "network_type": c.network_type,
                "priority": c.priority,
            })).collect::<Vec<_>>()
        ).map_err(|e| ServerError::Internal(e.to_string()))?;
        let now = chrono_now_secs();

        let db = self.db.lock().await;
        db.execute(
            "INSERT INTO presence (user_id, device_name, candidates, last_heartbeat, status)
             VALUES (?1, ?2, ?3, ?4, 'online')
             ON CONFLICT(user_id) DO UPDATE SET device_name=?2, candidates=?3, last_heartbeat=?4, status='online'",
            params![user_id, device_name, candidates_json, now],
        ).map_err(|e| ServerError::Database(e.to_string()))?;

        Ok(())
    }

    pub async fn list_online_peers(&self) -> Result<Vec<swiftsend_proto::signaling::PeerInfo>, ServerError> {
        let db = self.db.lock().await;
        let timeout = chrono_now_secs() as i64 - 30;
        let mut stmt = db.prepare(
            "SELECT u.user_id, u.nickname, p.device_name, p.candidates
             FROM users u JOIN presence p ON u.user_id = p.user_id
             WHERE p.status = 'online' AND p.last_heartbeat > ?1",
        ).map_err(|e| ServerError::Database(e.to_string()))?;

        let rows = stmt.query_map(params![timeout], |row| {
            let user_id: String = row.get(0)?;
            let nickname: String = row.get(1)?;
            let device_name: String = row.get(2)?;
            let candidates_json: String = row.get(3)?;
            Ok((user_id, nickname, device_name, candidates_json))
        }).map_err(|e| ServerError::Database(e.to_string()))?;

        let mut peers = Vec::new();
        for row in rows {
            let (user_id, nickname, device_name, candidates_json) = row
                .map_err(|e| ServerError::Database(e.to_string()))?;
            let candidates: Vec<Candidate> = serde_json::from_str::<Vec<serde_json::Value>>(&candidates_json)
                .unwrap_or_default()
                .into_iter()
                .map(|v| Candidate {
                    ip: v.get("ip").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                    port: v.get("port").and_then(|v| v.as_u64()).unwrap_or(0) as u32,
                    network_type: v.get("network_type").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                    priority: v.get("priority").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
                })
                .collect();
            peers.push(swiftsend_proto::signaling::PeerInfo {
                user_id,
                nickname,
                device_name,
                online: true,
                candidates,
            });
        }
        Ok(peers)
    }

    pub async fn get_user_public_key(&self, user_id: &str) -> Result<Option<Vec<u8>>, ServerError> {
        let db = self.db.lock().await;
        let result: Option<Vec<u8>> = db.query_row(
            "SELECT public_key FROM users WHERE user_id = ?1",
            params![user_id],
            |row| row.get(0),
        ).optional().map_err(|e| ServerError::Database(e.to_string()))?;
        Ok(result)
    }

    pub fn db(&self) -> Arc<Mutex<Connection>> {
        self.db.clone()
    }
}

fn chrono_now_secs() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}
