use crate::domain::bussines::{BusinessSchedule, Bussines, BussinesCategory};
use crate::domain::errors::InfraestructureResult;
use crate::domain::tasks::BusinessTask;
use crate::impl_pg_repository;
use uuid::Uuid;

impl_pg_repository!(BussinesRepository, Bussines, Uuid, "businesses");

impl BussinesRepository {
    pub async fn create(&self, b: &Bussines) -> InfraestructureResult<Bussines> {
        let query = r#"
            INSERT INTO businesses (
                id, colaborator_id, name, address, category, status, services, inventory,
                bio, accepts_invoicing,
                schedule, schedule_config, transport, transport_type, coverage, coordinates,
                exclude_unsafe_zones, base_lat, base_lng, coverage_radius_km
            ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18, $19, $20)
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
            .bind(&b.bio)
            .bind(b.accepts_invoicing)
            .bind(&b.schedule)
            .bind(&b.schedule_config)
            .bind(&b.transport)
            .bind(&b.transport_type)
            .bind(&b.coverage)
            .bind(&b.coordinates)
            .bind(b.exclude_unsafe_zones)
            .bind(b.base_lat)
            .bind(b.base_lng)
            .bind(b.coverage_radius_km)
            .fetch_one(&self.pool)
            .await
            .map_err(crate::domain::errors::InfraestructureError::DatabaseError)
    }

    pub async fn find_all_by_colaborator_id(&self, colaborator_id: Uuid) -> InfraestructureResult<Vec<Bussines>> {
        let query = "SELECT * FROM businesses WHERE colaborator_id = $1 ORDER BY name ASC";
        sqlx::query_as::<sqlx::Postgres, Bussines>(query)
            .bind(colaborator_id)
            .fetch_all(&self.pool)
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

    #[allow(clippy::too_many_arguments)]
    pub async fn update_details(
        &self,
        id: Uuid,
        name: &str,
        address: &str,
        category: &BussinesCategory,
        services: &sqlx::types::Json<Vec<BusinessTask>>,
        inventory: Option<&str>,
        bio: Option<&str>,
        accepts_invoicing: bool,
    ) -> InfraestructureResult<Bussines> {
        let query = r#"
            UPDATE businesses
            SET name = $1, address = $2, category = $3, services = $4, inventory = $5,
                bio = $6, accepts_invoicing = $7
            WHERE id = $8
            RETURNING *
        "#;
        sqlx::query_as::<sqlx::Postgres, Bussines>(query)
            .bind(name)
            .bind(address)
            .bind(category)
            .bind(services)
            .bind(inventory)
            .bind(bio)
            .bind(accepts_invoicing)
            .bind(id)
            .fetch_one(&self.pool)
            .await
            .map_err(crate::domain::errors::InfraestructureError::DatabaseError)
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn update_facilities(
        &self,
        id: Uuid,
        schedule: Option<&str>,
        schedule_config: Option<&sqlx::types::Json<BusinessSchedule>>,
        transport: Option<&str>,
        transport_type: Option<&str>,
        coverage: Option<&str>,
        coordinates: Option<&str>,
        exclude_unsafe_zones: bool,
        base_lat: Option<f64>,
        base_lng: Option<f64>,
        coverage_radius_km: Option<f64>,
    ) -> InfraestructureResult<Bussines> {
        let query = r#"
            UPDATE businesses
            SET schedule = $1,
                schedule_config = $2,
                transport = $3,
                transport_type = $4,
                coverage = $5,
                coordinates = $6,
                exclude_unsafe_zones = $7,
                base_lat = $8,
                base_lng = $9,
                coverage_radius_km = $10
            WHERE id = $11
            RETURNING *
        "#;
        sqlx::query_as::<sqlx::Postgres, Bussines>(query)
            .bind(schedule)
            .bind(schedule_config)
            .bind(transport)
            .bind(transport_type)
            .bind(coverage)
            .bind(coordinates)
            .bind(exclude_unsafe_zones)
            .bind(base_lat)
            .bind(base_lng)
            .bind(coverage_radius_km)
            .bind(id)
            .fetch_one(&self.pool)
            .await
            .map_err(crate::domain::errors::InfraestructureError::DatabaseError)
    }

    pub async fn find_verified_available_by_category(
        &self,
        category: &BussinesCategory,
    ) -> InfraestructureResult<Vec<Bussines>> {
        let query = r#"
            SELECT b.*
            FROM businesses b
            JOIN collaborators c ON c.id = b.colaborator_id
            WHERE b.category = $1
              AND b.status = 'Available'
              AND c.state = 'Verified'
        "#;
        sqlx::query_as::<sqlx::Postgres, Bussines>(query)
            .bind(category)
            .fetch_all(&self.pool)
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
