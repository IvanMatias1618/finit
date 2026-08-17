// Macro genérica para implementar repositorios PostgreSQL con operaciones CRUD estándar.
#[macro_export]
macro_rules! impl_pg_repository {
    ($repo_name:ident, $entity:ident, $id_type:ty, $table_name:expr) => {
        #[derive(Clone)]
        pub struct $repo_name {
            pub pool: sqlx::PgPool,
        }

        impl $repo_name {
            pub fn new(pool: sqlx::PgPool) -> Self {
                Self { pool }
            }

            pub async fn find_by_id(
                &self,
                id: $id_type,
            ) -> $crate::domain::errors::InfraestructureResult<Option<$entity>> {
                let query = format!("SELECT * FROM {} WHERE id = $1", $table_name);
                sqlx::query_as::<sqlx::Postgres, $entity>(&query)
                    .bind(id)
                    .fetch_optional(&self.pool)
                    .await
                    .map_err($crate::domain::errors::InfraestructureError::DatabaseError)
            }

            pub async fn find_all(
                &self,
                limit: i64,
                offset: i64,
            ) -> $crate::domain::errors::InfraestructureResult<Vec<$entity>> {
                let query = format!("SELECT * FROM {} LIMIT $1 OFFSET $2", $table_name);
                sqlx::query_as::<sqlx::Postgres, $entity>(&query)
                    .bind(limit)
                    .bind(offset)
                    .fetch_all(&self.pool)
                    .await
                    .map_err($crate::domain::errors::InfraestructureError::DatabaseError)
            }

            pub async fn count(&self) -> $crate::domain::errors::InfraestructureResult<i64> {
                let query = format!("SELECT COUNT(*) FROM {}", $table_name);
                sqlx::query_scalar::<_, i64>(&query)
                    .fetch_one(&self.pool)
                    .await
                    .map_err($crate::domain::errors::InfraestructureError::DatabaseError)
            }

            pub async fn delete_by_id(
                &self,
                id: $id_type,
            ) -> $crate::domain::errors::InfraestructureResult<bool> {
                let query = format!("DELETE FROM {} WHERE id = $1", $table_name);
                let result = sqlx::query(&query)
                    .bind(id)
                    .execute(&self.pool)
                    .await
                    .map_err($crate::domain::errors::InfraestructureError::DatabaseError)?;

                Ok(result.rows_affected() > 0)
            }

            /// Helper genérico para ejecutar consultas INSERT / UPDATE que retornen la entidad (RETURNING *)
            pub async fn execute_insert(
                &self,
                query: &str,
                bind_fn: impl FnOnce(
                    sqlx::query::QueryAs<'_, sqlx::Postgres, $entity, sqlx::postgres::PgArguments>,
                ) -> sqlx::query::QueryAs<'_, sqlx::Postgres, $entity, sqlx::postgres::PgArguments>,
            ) -> $crate::domain::errors::InfraestructureResult<$entity> {
                let query_as = sqlx::query_as::<sqlx::Postgres, $entity>(query);
                bind_fn(query_as)
                    .fetch_one(&self.pool)
                    .await
                    .map_err($crate::domain::errors::InfraestructureError::DatabaseError)
            }
        }
    };
}
