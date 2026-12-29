use crate::domain::errors::InfraestructureResult;
use crate::domain::user::User;
use crate::impl_pg_repository;
use uuid::Uuid;

impl_pg_repository!(UserRepository, User, Uuid, "users");

impl UserRepository {
    pub async fn create(&self, user: &User) -> InfraestructureResult<User> {
        let query = r#"
            INSERT INTO users (id, name, rol, hash, email, created_at, terms_accepted_at, terms_version)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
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
        let query = "UPDATE users SET hash = $1 WHERE id = $2 RETURNING *";
        sqlx::query_as::<sqlx::Postgres, User>(query)
            .bind(new_hash)
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(crate::domain::errors::InfraestructureError::DatabaseError)
    }

    pub async fn ping(&self) -> InfraestructureResult<()> {
        sqlx::query("SELECT 1")
            .execute(&self.pool)
            .await
            .map(|_| ())
            .map_err(crate::domain::errors::InfraestructureError::DatabaseError)
    }
}
