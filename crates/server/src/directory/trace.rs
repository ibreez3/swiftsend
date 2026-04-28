use rusqlite::{params, Connection, OptionalExtension};
use std::sync::Arc;
use tokio::sync::Mutex;

pub struct TraceService {
    db: Arc<Mutex<Connection>>,
}

impl TraceService {
    pub fn new(db: Arc<Mutex<Connection>>) -> Self {
        Self { db }
    }

    pub async fn create_transfer(
        &self,
        transfer_id: &str,
        from_user_id: &str,
        to_user_id: &str,
        file_count: u32,
        total_bytes: u64,
    ) -> Result<(), String> {
        let db = self.db.lock().await;
        db.execute(
            "INSERT INTO transfer_trace (transfer_id, from_user_id, to_user_id, file_count, total_bytes, status)
             VALUES (?1, ?2, ?3, ?4, ?5, 'pending')",
            params![transfer_id, from_user_id, to_user_id, file_count as i32, total_bytes as i64],
        ).map_err(|e| e.to_string())?;
        Ok(())
    }

    pub async fn update_status(
        &self,
        transfer_id: &str,
        status: &str,
        fail_reason: Option<&str>,
        mode: Option<&str>,
    ) -> Result<(), String> {
        let db = self.db.lock().await;
        let now = now_secs();

        let status_field = match status {
            "accepted" => "accepted_at",
            "running" => "started_at",
            "success" | "failed" | "canceled" | "rejected" => "completed_at",
            _ => "updated_at",
        };

        db.execute(
            &format!(
                "UPDATE transfer_trace SET status = ?1, fail_reason = ?2, mode = COALESCE(?3, mode), {} = ?4 WHERE transfer_id = ?5",
                status_field
            ),
            params![status, fail_reason, mode, now, transfer_id],
        ).map_err(|e| e.to_string())?;
        Ok(())
    }

    pub async fn get_transfer(
        &self,
        transfer_id: &str,
    ) -> Result<Option<TransferTrace>, String> {
        let db = self.db.lock().await;
        let result = db.query_row(
            "SELECT transfer_id, from_user_id, to_user_id, file_count, total_bytes, mode, status, fail_reason, created_at, completed_at
             FROM transfer_trace WHERE transfer_id = ?1",
            params![transfer_id],
            |row| {
                Ok(TransferTrace {
                    transfer_id: row.get(0)?,
                    from_user_id: row.get(1)?,
                    to_user_id: row.get(2)?,
                    file_count: row.get(3)?,
                    total_bytes: row.get::<_, i64>(4)? as u64,
                    mode: row.get(5)?,
                    status: row.get(6)?,
                    fail_reason: row.get(7)?,
                    created_at: row.get(8)?,
                    completed_at: row.get(9)?,
                })
            },
        ).optional().map_err(|e| e.to_string())?;
        Ok(result)
    }
}

#[derive(Debug, Clone)]
pub struct TransferTrace {
    pub transfer_id: String,
    pub from_user_id: String,
    pub to_user_id: String,
    pub file_count: i32,
    pub total_bytes: u64,
    pub mode: Option<String>,
    pub status: String,
    pub fail_reason: Option<String>,
    pub created_at: i64,
    pub completed_at: Option<i64>,
}

fn now_secs() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}
