use crate::domain::bussines::{Bussines, BussinesCategory};
use crate::domain::errors::InfraestructureResult;
use crate::domain::tasks::BusinessTask;
use crate::impl_pg_repository;
use uuid::Uuid;

impl_pg_repository!(BussinesRepository, Bussines, Uuid, "businesses");

impl BussinesRepository {
    pub async fn create(&self, b: &Bussines) -> InfraestructureResult<Bussines> {
        let query = r#"
            INSERT INTO businesses (
                id, colaborator_id, name, address, category, status, services, inventory, schedule, transport, coverage, coordinates
            ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)
            RETURNING *
        "#;
        sqlx::query_as::<sqlx::Postgres, Bussines>(query)
            .bind(b.id)
            .bind(b.colaborator_id)
            .bind(&b.name)
            .bind(&b.address)
            .bind(&b.category)
            .bind(b.status)
            .bind(&b.services)
            .bind(&b.inventory)
            .bind(&b.schedule)
            .bind(&b.transport)
            .bind(&b.coverage)
            .bind(&b.coordinates)
            .fetch_one(&self.pool)
            .await
            .map_err(crate::domain::errors::InfraestructureError::DatabaseError)
    }

    pub async fn find_by_colaborator_id(&self, colaborator_id: Uuid) -> InfraestructureResult<Option<Bussines>> {
        let query = "SELECT * FROM businesses WHERE colaborator_id = $1";
        sqlx::query_as::<sqlx::Postgres, Bussines>(query)
            .bind(colaborator_id)
            .fetch_optional(&self.pool)
            .await
            .map_err(crate::domain::errors::InfraestructureError::DatabaseError)
    }

    pub async fn update_details(
        &self,
        id: Uuid,
        name: &str,
        address: &str,
        category: &BussinesCategory,
        services: &sqlx::types::Json<Vec<BusinessTask>>,
        inventory: Option<&str>,
    ) -> InfraestructureResult<Bussines> {
        let query = r#"
            UPDATE businesses
            SET name = $1, address = $2, category = $3, services = $4, inventory = $5
            WHERE id = $6
            RETURNING *
        "#;
        sqlx::query_as::<sqlx::Postgres, Bussines>(query)
            .bind(name)
            .bind(address)
            .bind(category)
            .bind(services)
            .bind(inventory)
            .bind(id)
            .fetch_one(&self.pool)
            .await
            .map_err(crate::domain::errors::InfraestructureError::DatabaseError)
    }

    pub async fn update_facilities(
        &self,
        id: Uuid,
        schedule: Option<&str>,
        transport: Option<&str>,
        coverage: Option<&str>,
        coordinates: Option<&str>,
    ) -> InfraestructureResult<Bussines> {
        let query = r#"
            UPDATE businesses
            SET schedule = $1, transport = $2, coverage = $3, coordinates = $4
            WHERE id = $5
            RETURNING *
        "#;
        sqlx::query_as::<sqlx::Postgres, Bussines>(query)
            .bind(schedule)
            .bind(transport)
            .bind(coverage)
            .bind(coordinates)
            .bind(id)
            .fetch_one(&self.pool)
            .await
            .map_err(crate::domain::errors::InfraestructureError::DatabaseError)
    }

    pub async fn find_by_category(&self, category: &BussinesCategory) -> InfraestructureResult<Vec<Bussines>> {
        let query = "SELECT * FROM businesses WHERE category = $1 AND status = 'Available'";
        sqlx::query_as::<sqlx::Postgres, Bussines>(query)
            .bind(category)
            .fetch_all(&self.pool)
            .await
            .map_err(crate::domain::errors::InfraestructureError::DatabaseError)
    }
}
