use crate::domain::colaborator::{Colaborator, VerifyStatus};
use crate::domain::errors::InfraestructureResult;
use crate::impl_pg_repository;
use uuid::Uuid;

impl_pg_repository!(CollaboratorRepository, Colaborator, Uuid, "collaborators");

impl CollaboratorRepository {
    pub async fn create(&self, colab: &Colaborator) -> InfraestructureResult<Colaborator> {
        let query = "INSERT INTO collaborators (id, user_id, registrated_at, state) VALUES ($1, $2, $3, $4) RETURNING *";
        sqlx::query_as::<sqlx::Postgres, Colaborator>(query)
            .bind(colab.id)
            .bind(colab.user_id)
            .bind(colab.registrated_at)
            .bind(colab.state)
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

    pub async fn update_state(&self, id: Uuid, state: VerifyStatus) -> InfraestructureResult<Option<Colaborator>> {
        let query = "UPDATE collaborators SET state = $1 WHERE id = $2 RETURNING *";
        sqlx::query_as::<sqlx::Postgres, Colaborator>(query)
            .bind(state)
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
