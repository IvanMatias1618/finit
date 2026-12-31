use crate::domain::errors::InfraestructureResult;
use crate::domain::user::User;
use crate::impl_pg_repository;
use uuid::Uuid;

impl_pg_repository!(UserRepository, User, Uuid, "users");

impl UserRepository {
    pub async fn create(&self, user: &User) -> InfraestructureResult<User> {
        let query = r#"
            INSERT INTO users (id, name, rol, hash, email, created_at, terms_accepted_at, terms_version, phone, avatar_path, avatar_updated_at, token_version, failed_login_attempts, locked_until, email_verified_at)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15)
            RETURNING *
        "#;
        sqlx::query_as::<sqlx::Postgres, User>(query)
            .bind(user.id)
            .bind(&user.name)
            .bind(user.rol)
            .bind(&user.hash)
            .bind(&user.email)
            .bind(user.created_at)
            .bind(user.terms_accepted_at)
            .bind(&user.terms_version)
            .bind(&user.phone)
            .bind(&user.avatar_path)
            .bind(user.avatar_updated_at)
            .bind(user.token_version)
            .bind(user.failed_login_attempts)
            .bind(user.locked_until)
            .bind(user.email_verified_at)
            .fetch_one(&self.pool)
            .await
            .map_err(crate::domain::errors::InfraestructureError::DatabaseError)
    }

    pub async fn find_by_email(&self, email: &str) -> InfraestructureResult<Option<User>> {
        let query = "SELECT * FROM users WHERE LOWER(email) = LOWER($1)";
        sqlx::query_as::<sqlx::Postgres, User>(query)
            .bind(email.trim())
            .fetch_optional(&self.pool)
            .await
            .map_err(crate::domain::errors::InfraestructureError::DatabaseError)
    }

    pub async fn update_rol(
        &self,
        id: Uuid,
        rol: crate::domain::user::Rol,
    ) -> InfraestructureResult<Option<User>> {
        let query = "UPDATE users SET rol = $1 WHERE id = $2 RETURNING *";
        sqlx::query_as::<sqlx::Postgres, User>(query)
            .bind(rol)
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(crate::domain::errors::InfraestructureError::DatabaseError)
    }

    pub async fn update_password_hash(
        &self,
        id: Uuid,
        new_hash: &str,
    ) -> InfraestructureResult<Option<User>> {
        let query = "UPDATE users SET hash = $1, token_version = token_version + 1 WHERE id = $2 RETURNING *";
        sqlx::query_as::<sqlx::Postgres, User>(query)
            .bind(new_hash)
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(crate::domain::errors::InfraestructureError::DatabaseError)
    }

    pub async fn update_profile(
        &self,
        id: Uuid,
        name: &str,
        phone: Option<&str>,
    ) -> InfraestructureResult<Option<User>> {
        let query = "UPDATE users SET name = $1, phone = $2 WHERE id = $3 RETURNING *";
        sqlx::query_as::<sqlx::Postgres, User>(query)
            .bind(name)
            .bind(phone)
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(crate::domain::errors::InfraestructureError::DatabaseError)
    }

    pub async fn update_profile_with_preferences(
        &self,
        id: Uuid,
        name: &str,
        phone: Option<&str>,
        preferences: &crate::domain::user::ClientPreferences,
    ) -> InfraestructureResult<Option<User>> {
        let query = "UPDATE users SET name = $1, phone = $2, preferences_json = $3 WHERE id = $4 RETURNING *";
        sqlx::query_as::<sqlx::Postgres, User>(query)
            .bind(name)
            .bind(phone)
            .bind(sqlx::types::Json(preferences.clone()))
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(crate::domain::errors::InfraestructureError::DatabaseError)
    }

    pub async fn get_client_rating_summary(&self, client_id: Uuid) -> InfraestructureResult<(Option<f64>, i64)> {
        let row: (Option<f64>, i64) = sqlx::query_as(
            "SELECT AVG(rating)::double precision, COUNT(*)::bigint FROM client_reviews WHERE client_id = $1",
        )
        .bind(client_id)
        .fetch_one(&self.pool)
        .await
        .map_err(crate::domain::errors::InfraestructureError::DatabaseError)?;
        let rounded = row.0.map(|v| (v * 100.0).round() / 100.0);
        Ok((rounded, row.1))
    }

    pub async fn update_avatar(
        &self,
        id: Uuid,
        avatar_path: Option<&str>,
    ) -> InfraestructureResult<Option<User>> {
        match avatar_path {
            Some(path) => sqlx::query_as::<sqlx::Postgres, User>(
                "UPDATE users SET avatar_path = $1, avatar_updated_at = NOW() WHERE id = $2 RETURNING *",
            )
            .bind(path)
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(crate::domain::errors::InfraestructureError::DatabaseError),
            None => sqlx::query_as::<sqlx::Postgres, User>(
                "UPDATE users SET avatar_path = NULL, avatar_updated_at = NULL WHERE id = $1 RETURNING *",
            )
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(crate::domain::errors::InfraestructureError::DatabaseError),
        }
    }

    pub async fn ping(&self) -> InfraestructureResult<()> {
        sqlx::query("SELECT 1")
            .execute(&self.pool)
            .await
            .map(|_| ())
            .map_err(crate::domain::errors::InfraestructureError::DatabaseError)
    }

    pub async fn record_failed_login(
        &self,
        id: Uuid,
        attempts: i32,
        locked_until: Option<chrono::DateTime<chrono::Utc>>,
    ) -> InfraestructureResult<()> {
        sqlx::query("UPDATE users SET failed_login_attempts = $1, locked_until = $2 WHERE id = $3")
            .bind(attempts)
            .bind(locked_until)
            .bind(id)
            .execute(&self.pool)
            .await
            .map(|_| ())
            .map_err(crate::domain::errors::InfraestructureError::DatabaseError)
    }

    pub async fn reset_failed_logins(&self, id: Uuid) -> InfraestructureResult<()> {
        sqlx::query("UPDATE users SET failed_login_attempts = 0, locked_until = NULL WHERE id = $1")
            .bind(id)
            .execute(&self.pool)
            .await
            .map(|_| ())
            .map_err(crate::domain::errors::InfraestructureError::DatabaseError)
    }
}
