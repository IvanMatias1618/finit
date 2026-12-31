use crate::domain::errors::{InfraestructureError, InfraestructureResult};
use chrono::{DateTime, Utc};
use sqlx::{FromRow, PgPool};
use uuid::Uuid;

#[derive(Debug, Clone, FromRow)]
pub struct EmailVerificationToken {
    pub id: Uuid,
    pub user_id: Uuid,
    pub token_hash: String,
    pub expires_at: DateTime<Utc>,
    pub used_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

#[derive(Clone)]
pub struct EmailVerificationRepository {
    pool: PgPool,
}

impl EmailVerificationRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    pub async fn create(
        &self,
        user_id: Uuid,
        token_hash: &str,
        expires_at: DateTime<Utc>,
    ) -> InfraestructureResult<EmailVerificationToken> {
        let query = r#"
            INSERT INTO email_verification_tokens (id, user_id, token_hash, expires_at)
            VALUES ($1, $2, $3, $4)
            RETURNING *
        "#;
        sqlx::query_as::<sqlx::Postgres, EmailVerificationToken>(query)
            .bind(Uuid::new_v4())
            .bind(user_id)
            .bind(token_hash)
            .bind(expires_at)
            .fetch_one(&self.pool)
            .await
            .map_err(InfraestructureError::DatabaseError)
    }

    pub async fn find_valid_by_hash(
        &self,
        token_hash: &str,
    ) -> InfraestructureResult<Option<EmailVerificationToken>> {
        let query = r#"
            SELECT * FROM email_verification_tokens
            WHERE token_hash = $1
              AND used_at IS NULL
              AND expires_at > NOW()
        "#;
        sqlx::query_as::<sqlx::Postgres, EmailVerificationToken>(query)
            .bind(token_hash)
            .fetch_optional(&self.pool)
            .await
            .map_err(InfraestructureError::DatabaseError)
    }

    pub async fn last_created_at_for_user(
        &self,
        user_id: Uuid,
    ) -> InfraestructureResult<Option<DateTime<Utc>>> {
        let row: Option<(DateTime<Utc>,)> = sqlx::query_as(
            "SELECT created_at FROM email_verification_tokens WHERE user_id = $1 ORDER BY created_at DESC LIMIT 1",
        )
        .bind(user_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(InfraestructureError::DatabaseError)?;
        Ok(row.map(|r| r.0))
    }

    /// Marca el token como usado, invalida tokens previos pendientes y establece `email_verified_at`.
    pub async fn consume_and_verify_email(
        &self,
        token_id: Uuid,
        user_id: Uuid,
    ) -> InfraestructureResult<()> {
        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(InfraestructureError::DatabaseError)?;

        let updated = sqlx::query(
            r#"
            UPDATE email_verification_tokens
            SET used_at = NOW()
            WHERE id = $1
              AND used_at IS NULL
              AND expires_at > NOW()
            "#,
        )
        .bind(token_id)
        .execute(&mut *tx)
        .await
        .map_err(InfraestructureError::DatabaseError)?;

        if updated.rows_affected() == 0 {
            tx.rollback()
                .await
                .map_err(InfraestructureError::DatabaseError)?;
            return Err(InfraestructureError::DatabaseError(sqlx::Error::RowNotFound));
        }

        sqlx::query(
            "UPDATE users SET email_verified_at = COALESCE(email_verified_at, NOW()) WHERE id = $1",
        )
        .bind(user_id)
        .execute(&mut *tx)
        .await
        .map_err(InfraestructureError::DatabaseError)?;

        sqlx::query(
            "UPDATE email_verification_tokens SET used_at = NOW() WHERE user_id = $1 AND used_at IS NULL",
        )
        .bind(user_id)
        .execute(&mut *tx)
        .await
        .map_err(InfraestructureError::DatabaseError)?;

        tx.commit()
            .await
            .map_err(InfraestructureError::DatabaseError)?;

        Ok(())
    }
}
