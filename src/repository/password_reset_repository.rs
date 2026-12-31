use crate::domain::errors::{InfraestructureError, InfraestructureResult};
use chrono::{DateTime, Utc};
use sqlx::{FromRow, PgPool};
use uuid::Uuid;

#[derive(Debug, Clone, FromRow)]
pub struct PasswordResetToken {
    pub id: Uuid,
    pub user_id: Uuid,
    pub token_hash: String,
    pub expires_at: DateTime<Utc>,
    pub used_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

#[derive(Clone)]
pub struct PasswordResetRepository {
    pool: PgPool,
}

impl PasswordResetRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    pub async fn create(
        &self,
        user_id: Uuid,
        token_hash: &str,
        expires_at: DateTime<Utc>,
    ) -> InfraestructureResult<PasswordResetToken> {
        let query = r#"
            INSERT INTO password_reset_tokens (id, user_id, token_hash, expires_at)
            VALUES ($1, $2, $3, $4)
            RETURNING *
        "#;
        sqlx::query_as::<sqlx::Postgres, PasswordResetToken>(query)
            .bind(Uuid::new_v4())
            .bind(user_id)
            .bind(token_hash)
            .bind(expires_at)
            .fetch_one(&self.pool)
            .await
            .map_err(InfraestructureError::DatabaseError)
    }

    /// Busca un token vigente (no expirado y no usado) por su hash SHA-256.
    pub async fn find_valid_by_hash(
        &self,
        token_hash: &str,
    ) -> InfraestructureResult<Option<PasswordResetToken>> {
        let query = r#"
            SELECT * FROM password_reset_tokens
            WHERE token_hash = $1
              AND used_at IS NULL
              AND expires_at > NOW()
        "#;
        sqlx::query_as::<sqlx::Postgres, PasswordResetToken>(query)
            .bind(token_hash)
            .fetch_optional(&self.pool)
            .await
            .map_err(InfraestructureError::DatabaseError)
    }

    /// Actualiza la contraseña del usuario e invalida todos sus tokens de recuperación pendientes
    /// dentro de una única transacción atómica.
    pub async fn consume_token_and_update_password(
        &self,
        token_id: Uuid,
        user_id: Uuid,
        new_password_hash: &str,
    ) -> InfraestructureResult<()> {
        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(InfraestructureError::DatabaseError)?;

        let updated = sqlx::query(
            r#"
            UPDATE password_reset_tokens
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
            "UPDATE users SET hash = $1, token_version = token_version + 1, failed_login_attempts = 0, locked_until = NULL WHERE id = $2",
        )
            .bind(new_password_hash)
            .bind(user_id)
            .execute(&mut *tx)
            .await
            .map_err(InfraestructureError::DatabaseError)?;

        sqlx::query(
            "UPDATE password_reset_tokens SET used_at = NOW() WHERE user_id = $1 AND used_at IS NULL",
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
