use crate::domain::errors::InfraestructureResult;
use crate::domain::user::User;
use crate::impl_pg_repository;
use uuid::Uuid;

impl_pg_repository!(UserRepository, User, Uuid, "users");

impl UserRepository {
    pub async fn create(&self, user: &User) -> InfraestructureResult<User> {
        let query = "INSERT INTO users (id, name, rol, hash, email, created_at) VALUES ($1, $2, $3, $4, $5, $6) RETURNING *";
        sqlx::query_as::<sqlx::Postgres, User>(query)
            .bind(user.id)
            .bind(&user.name)
            .bind(user.rol)
            .bind(&user.hash)
            .bind(&user.email)
            .bind(user.created_at)
            .fetch_one(&self.pool)
            .await
            .map_err(crate::domain::errors::InfraestructureError::DatabaseError)
    }

    pub async fn find_by_email(&self, email: &str) -> InfraestructureResult<Option<User>> {
        let query = "SELECT * FROM users WHERE email = $1";
        sqlx::query_as::<sqlx::Postgres, User>(query)
            .bind(email)
            .fetch_optional(&self.pool)
            .await
            .map_err(crate::domain::errors::InfraestructureError::DatabaseError)
    }

    pub async fn update_rol(&self, id: Uuid, rol: crate::domain::user::Rol) -> InfraestructureResult<Option<User>> {
        let query = "UPDATE users SET rol = $1 WHERE id = $2 RETURNING *";
        sqlx::query_as::<sqlx::Postgres, User>(query)
            .bind(rol)
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(crate::domain::errors::InfraestructureError::DatabaseError)
    }
}

