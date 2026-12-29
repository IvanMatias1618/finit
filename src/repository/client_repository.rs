use crate::domain::client_profile::{FavoriteCollaboratorSummary, SavedAddress};
use crate::domain::errors::{InfraestructureError, InfraestructureResult};
use sqlx::PgPool;
use uuid::Uuid;

#[derive(Clone)]
pub struct ClientProfileRepository {
    pool: PgPool,
}

impl ClientProfileRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    pub async fn list_addresses(&self, user_id: Uuid) -> InfraestructureResult<Vec<SavedAddress>> {
        sqlx::query_as::<_, SavedAddress>(
            r#"
            SELECT id, user_id, label, address_line, reference, postal_code, coordinates,
                   is_default, created_at, updated_at
            FROM saved_addresses
            WHERE user_id = $1
            ORDER BY is_default DESC, created_at DESC
            "#,
        )
        .bind(user_id)
        .fetch_all(&self.pool)
        .await
        .map_err(InfraestructureError::DatabaseError)
    }

    pub async fn create_address(&self, addr: &SavedAddress) -> InfraestructureResult<SavedAddress> {
        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(InfraestructureError::DatabaseError)?;

        let existing_count: (i64,) =
            sqlx::query_as("SELECT COUNT(*) FROM saved_addresses WHERE user_id = $1")
                .bind(addr.user_id)
                .fetch_one(&mut *tx)
                .await
                .map_err(InfraestructureError::DatabaseError)?;

        let make_default = addr.is_default || existing_count.0 == 0;
        if make_default {
            sqlx::query("UPDATE saved_addresses SET is_default = FALSE WHERE user_id = $1")
                .bind(addr.user_id)
                .execute(&mut *tx)
                .await
                .map_err(InfraestructureError::DatabaseError)?;
        }

        let created = sqlx::query_as::<_, SavedAddress>(
            r#"
            INSERT INTO saved_addresses
                (id, user_id, label, address_line, reference, postal_code, coordinates, is_default, created_at, updated_at)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
            RETURNING id, user_id, label, address_line, reference, postal_code, coordinates, is_default, created_at, updated_at
            "#,
        )
        .bind(addr.id)
        .bind(addr.user_id)
        .bind(&addr.label)
        .bind(&addr.address_line)
        .bind(&addr.reference)
        .bind(&addr.postal_code)
        .bind(&addr.coordinates)
        .bind(make_default)
        .bind(addr.created_at)
        .bind(addr.updated_at)
        .fetch_one(&mut *tx)
        .await
        .map_err(InfraestructureError::DatabaseError)?;

        tx.commit()
            .await
            .map_err(InfraestructureError::DatabaseError)?;

        Ok(created)
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn update_address(
        &self,
        id: Uuid,
        user_id: Uuid,
        label: &str,
        address_line: &str,
        reference: Option<&str>,
        postal_code: Option<&str>,
        coordinates: Option<&str>,
        is_default: Option<bool>,
    ) -> InfraestructureResult<Option<SavedAddress>> {
        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(InfraestructureError::DatabaseError)?;

        let current: Option<SavedAddress> = sqlx::query_as(
            r#"
            SELECT id, user_id, label, address_line, reference, postal_code, coordinates,
                   is_default, created_at, updated_at
            FROM saved_addresses
            WHERE id = $1 AND user_id = $2
            "#,
        )
        .bind(id)
        .bind(user_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(InfraestructureError::DatabaseError)?;

        let Some(existing) = current else {
            return Ok(None);
        };

        let next_default = is_default.unwrap_or(existing.is_default);
        if next_default {
            sqlx::query("UPDATE saved_addresses SET is_default = FALSE WHERE user_id = $1")
                .bind(user_id)
                .execute(&mut *tx)
                .await
                .map_err(InfraestructureError::DatabaseError)?;
        }

        let updated = sqlx::query_as::<_, SavedAddress>(
            r#"
            UPDATE saved_addresses
            SET label = $1,
                address_line = $2,
                reference = $3,
                postal_code = $4,
                coordinates = $5,
                is_default = $6,
                updated_at = NOW()
            WHERE id = $7 AND user_id = $8
            RETURNING id, user_id, label, address_line, reference, postal_code, coordinates, is_default, created_at, updated_at
            "#,
        )
        .bind(label)
        .bind(address_line)
        .bind(reference)
        .bind(postal_code)
        .bind(coordinates)
        .bind(next_default)
        .bind(id)
        .bind(user_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(InfraestructureError::DatabaseError)?;

        tx.commit()
            .await
            .map_err(InfraestructureError::DatabaseError)?;

        Ok(updated)
    }

    pub async fn delete_address(&self, id: Uuid, user_id: Uuid) -> InfraestructureResult<bool> {
        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(InfraestructureError::DatabaseError)?;

        let deleted: Option<(bool,)> = sqlx::query_as(
            "DELETE FROM saved_addresses WHERE id = $1 AND user_id = $2 RETURNING is_default",
        )
        .bind(id)
        .bind(user_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(InfraestructureError::DatabaseError)?;

        let Some((was_default,)) = deleted else {
            return Ok(false);
        };

        if was_default {
            sqlx::query(
                r#"
                UPDATE saved_addresses
                SET is_default = TRUE
                WHERE id = (
                    SELECT id FROM saved_addresses
                    WHERE user_id = $1
                    ORDER BY created_at DESC
                    LIMIT 1
                )
                "#,
            )
            .bind(user_id)
            .execute(&mut *tx)
            .await
            .map_err(InfraestructureError::DatabaseError)?;
        }

        tx.commit()
            .await
            .map_err(InfraestructureError::DatabaseError)?;

        Ok(true)
    }

    pub async fn list_favorites(
        &self,
        user_id: Uuid,
    ) -> InfraestructureResult<Vec<FavoriteCollaboratorSummary>> {
        sqlx::query_as::<_, FavoriteCollaboratorSummary>(
            r#"
            SELECT
                c.id AS collaborator_id,
                c.user_id AS user_id,
                u.name AS display_name,
                b.name AS business_name,
                b.category AS category,
                COALESCE(AVG(r.rating)::double precision, 0.0) AS average_rating,
                COUNT(r.id)::bigint AS total_reviews,
                f.created_at AS created_at
            FROM favorite_collaborators f
            JOIN collaborators c ON c.id = f.collaborator_id
            JOIN users u ON u.id = c.user_id
            LEFT JOIN businesses b ON b.colaborator_id = c.id
            LEFT JOIN service_reviews r ON r.collaborator_id = c.id
            WHERE f.user_id = $1
            GROUP BY c.id, c.user_id, u.name, b.name, b.category, f.created_at
            ORDER BY f.created_at DESC
            "#,
        )
        .bind(user_id)
        .fetch_all(&self.pool)
        .await
        .map_err(InfraestructureError::DatabaseError)
    }

    pub async fn add_favorite(
        &self,
        user_id: Uuid,
        collaborator_id: Uuid,
    ) -> InfraestructureResult<()> {
        sqlx::query(
            r#"
            INSERT INTO favorite_collaborators (user_id, collaborator_id)
            VALUES ($1, $2)
            ON CONFLICT (user_id, collaborator_id) DO NOTHING
            "#,
        )
        .bind(user_id)
        .bind(collaborator_id)
        .execute(&self.pool)
        .await
        .map_err(InfraestructureError::DatabaseError)?;
        Ok(())
    }

    pub async fn remove_favorite(
        &self,
        user_id: Uuid,
        collaborator_id: Uuid,
    ) -> InfraestructureResult<bool> {
        let res = sqlx::query(
            "DELETE FROM favorite_collaborators WHERE user_id = $1 AND collaborator_id = $2",
        )
        .bind(user_id)
        .bind(collaborator_id)
        .execute(&self.pool)
        .await
        .map_err(InfraestructureError::DatabaseError)?;
        Ok(res.rows_affected() > 0)
    }
}
