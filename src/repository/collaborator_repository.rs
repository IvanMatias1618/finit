use crate::domain::colaborator::{Colaborator, VerifyStatus};
use crate::domain::errors::InfraestructureResult;
use crate::impl_pg_repository;
use uuid::Uuid;

impl_pg_repository!(CollaboratorRepository, Colaborator, Uuid, "collaborators");

impl CollaboratorRepository {
    pub async fn create(&self, colab: &Colaborator) -> InfraestructureResult<Colaborator> {
        let query = r#"
            INSERT INTO collaborators (id, user_id, registrated_at, state, rejection_reason, reviewed_at, reviewed_by)
            VALUES ($1, $2, $3, $4, $5, $6, $7)
            RETURNING *
        "#;
        sqlx::query_as::<sqlx::Postgres, Colaborator>(query)
            .bind(colab.id)
            .bind(colab.user_id)
            .bind(colab.registrated_at)
            .bind(colab.state)
            .bind(&colab.rejection_reason)
            .bind(colab.reviewed_at)
            .bind(colab.reviewed_by)
            .fetch_one(&self.pool)
            .await
            .map_err(crate::domain::errors::InfraestructureError::DatabaseError)
    }

    pub async fn find_by_user_id(&self, user_id: Uuid) -> InfraestructureResult<Option<Colaborator>> {
        let query = "SELECT * FROM collaborators WHERE user_id = $1";
        sqlx::query_as::<sqlx::Postgres, Colaborator>(query)
            .bind(user_id)
            .fetch_optional(&self.pool)
            .await
            .map_err(crate::domain::errors::InfraestructureError::DatabaseError)
    }

    pub async fn update_state(
        &self,
        id: Uuid,
        state: VerifyStatus,
    ) -> InfraestructureResult<Option<Colaborator>> {
        let query = "UPDATE collaborators SET state = $1 WHERE id = $2 RETURNING *";
        sqlx::query_as::<sqlx::Postgres, Colaborator>(query)
            .bind(state)
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(crate::domain::errors::InfraestructureError::DatabaseError)
    }

    /// Actualiza estado junto con metadatos de revisión administrativa.
    /// Si pasa a `WaitingRevision` o `Verified`, limpia cualquier motivo de rechazo previo.
    pub async fn record_review(
        &self,
        id: Uuid,
        state: VerifyStatus,
        reviewer_id: Option<Uuid>,
        rejection_reason: Option<&str>,
    ) -> InfraestructureResult<Option<Colaborator>> {
        let reason_to_store = match state {
            VerifyStatus::Rejected => rejection_reason
                .map(|r| r.trim())
                .filter(|r| !r.is_empty()),
            _ => None,
        };

        let query = r#"
            UPDATE collaborators
            SET state = $1,
                rejection_reason = $2,
                reviewed_at = CASE WHEN $3::uuid IS NOT NULL THEN NOW() ELSE reviewed_at END,
                reviewed_by = COALESCE($3::uuid, reviewed_by)
            WHERE id = $4
            RETURNING *
        "#;
        sqlx::query_as::<sqlx::Postgres, Colaborator>(query)
            .bind(state)
            .bind(reason_to_store)
            .bind(reviewer_id)
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(crate::domain::errors::InfraestructureError::DatabaseError)
    }

    pub async fn find_by_state(&self, state: VerifyStatus) -> InfraestructureResult<Vec<Colaborator>> {
        let query = "SELECT * FROM collaborators WHERE state = $1 ORDER BY registrated_at ASC";
        sqlx::query_as::<sqlx::Postgres, Colaborator>(query)
            .bind(state)
            .fetch_all(&self.pool)
            .await
            .map_err(crate::domain::errors::InfraestructureError::DatabaseError)
    }

    pub async fn find_pending_review(&self) -> InfraestructureResult<Vec<Colaborator>> {
        let query = "SELECT * FROM collaborators WHERE state IN ('WaitingRevision', 'OnRevision') ORDER BY registrated_at ASC";
        sqlx::query_as::<sqlx::Postgres, Colaborator>(query)
            .fetch_all(&self.pool)
            .await
            .map_err(crate::domain::errors::InfraestructureError::DatabaseError)
    }
}
