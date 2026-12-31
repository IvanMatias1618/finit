use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgPool};
use ts_rs::TS;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize, FromRow, TS)]
#[ts(export)]
pub struct AuditLogEntry {
    pub id: Uuid,
    pub actor_id: Option<Uuid>,
    pub actor_role: Option<String>,
    pub action: String,
    pub target_type: Option<String>,
    pub target_id: Option<String>,
    pub ip: Option<String>,
    #[ts(type = "Record<string, unknown>")]
    pub metadata_json: sqlx::types::Json<serde_json::Value>,
    pub created_at: DateTime<Utc>,
}

#[derive(Clone)]
pub struct AuditLogRepository {
    pool: PgPool,
}

impl AuditLogRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn record(
        &self,
        actor_id: Option<Uuid>,
        actor_role: Option<&str>,
        action: &str,
        target_type: Option<&str>,
        target_id: Option<&str>,
        ip: Option<&str>,
        metadata: serde_json::Value,
    ) -> Result<(), sqlx::Error> {
        sqlx::query(
            r#"
            INSERT INTO audit_logs (id, actor_id, actor_role, action, target_type, target_id, ip, metadata_json, created_at)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, NOW())
            "#,
        )
        .bind(Uuid::new_v4())
        .bind(actor_id)
        .bind(actor_role)
        .bind(action)
        .bind(target_type)
        .bind(target_id)
        .bind(ip)
        .bind(sqlx::types::Json(metadata))
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn list_recent(&self, limit: i64) -> Result<Vec<AuditLogEntry>, sqlx::Error> {
        let clamped = limit.clamp(1, 200);
        sqlx::query_as::<_, AuditLogEntry>(
            r#"
            SELECT id, actor_id, actor_role, action, target_type, target_id, ip, metadata_json, created_at
            FROM audit_logs
            ORDER BY created_at DESC
            LIMIT $1
            "#,
        )
        .bind(clamped)
        .fetch_all(&self.pool)
        .await
    }
}
