use crate::domain::pricing::UrgencyTier;
use crate::domain::service_request::{
    EvidenceStage, OfferStatus, ServiceEvidence, ServiceOffer, ServiceRequest, ServiceStatus,
};
use crate::domain::tasks::BusinessTask;
use chrono::{DateTime, Utc};
use sqlx::postgres::PgRow;
use sqlx::{PgPool, Row};
use uuid::Uuid;

#[derive(Clone)]
pub struct ServiceRequestRepository {
    pool: PgPool,
}

fn parse_urgency_tier(raw: &str) -> UrgencyTier {
    match raw.trim().to_lowercase().as_str() {
        "medium" => UrgencyTier::Medium,
        "urgent" => UrgencyTier::Urgent,
        _ => UrgencyTier::Normal,
    }
}

pub fn urgency_tier_as_str(tier: UrgencyTier) -> &'static str {
    match tier {
        UrgencyTier::Normal => "normal",
        UrgencyTier::Medium => "medium",
        UrgencyTier::Urgent => "urgent",
    }
}

fn row_to_service_request(row: &PgRow) -> Result<ServiceRequest, sqlx::Error> {
    let task_val: serde_json::Value = row.try_get("task_json")?;
    let task: BusinessTask = serde_json::from_value(task_val)
        .map_err(|e| sqlx::Error::Decode(Box::new(e)))?;
    let status_raw: String = row.try_get("status")?;
    let tier_raw: String = row.try_get("urgency_tier")?;

    Ok(ServiceRequest {
        id: row.try_get("id")?,
        client_id: row.try_get("client_id")?,
        collaborator_id: row.try_get("collaborator_id")?,
        category: row.try_get("category")?,
        task,
        task_label: row.try_get("task_label")?,
        description: row.try_get("description")?,
        address: row.try_get("address")?,
        coordinates: row.try_get("coordinates")?,
        neighborhood: row.try_get("neighborhood").ok().flatten(),
        postal_code: row.try_get("postal_code").ok().flatten(),
        lat: row.try_get("lat").ok().flatten(),
        lng: row.try_get("lng").ok().flatten(),
        urgency_tier: parse_urgency_tier(&tier_raw),
        force_urgent: row.try_get("force_urgent")?,
        quoted_price: row.try_get("quoted_price")?,
        status: ServiceStatus::parse_str(&status_raw).unwrap_or(ServiceStatus::Pending),
        cancelled_reason: row.try_get("cancelled_reason")?,
        created_at: row.try_get("created_at")?,
        updated_at: row.try_get("updated_at")?,
        completed_at: row.try_get("completed_at")?,
    })
}

fn row_to_offer(row: &PgRow) -> Result<ServiceOffer, sqlx::Error> {
    let status_raw: String = row.try_get("status")?;
    Ok(ServiceOffer {
        id: row.try_get("id")?,
        request_id: row.try_get("request_id")?,
        collaborator_id: row.try_get("collaborator_id")?,
        collaborator_name: row.try_get("collaborator_name").ok().flatten(),
        proposed_price: row.try_get("proposed_price")?,
        message: row.try_get("message")?,
        eta_minutes: row.try_get("eta_minutes")?,
        status: OfferStatus::parse_str(&status_raw).unwrap_or(OfferStatus::Pending),
        created_at: row.try_get("created_at")?,
    })
}

fn row_to_evidence(row: &PgRow) -> Result<(ServiceEvidence, String), sqlx::Error> {
    let stage_raw: String = row.try_get("stage")?;
    let file_path: String = row.try_get("file_path")?;
    let evidence = ServiceEvidence {
        id: row.try_get("id")?,
        request_id: row.try_get("request_id")?,
        uploaded_by: row.try_get("uploaded_by")?,
        stage: EvidenceStage::parse_str(&stage_raw).unwrap_or(EvidenceStage::Before),
        caption: row.try_get("caption")?,
        created_at: row.try_get("created_at")?,
    };
    Ok((evidence, file_path))
}

impl ServiceRequestRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    pub async fn create_request(&self, req: &ServiceRequest) -> Result<(), sqlx::Error> {
        let task_json = serde_json::to_value(&req.task)
            .map_err(|e| sqlx::Error::Encode(Box::new(e)))?;

        sqlx::query(
            r#"
            INSERT INTO service_requests (
                id, client_id, collaborator_id, category, task_json, task_label,
                description, address, coordinates, neighborhood, postal_code, lat, lng,
                urgency_tier, force_urgent,
                quoted_price, status, cancelled_reason, created_at, updated_at, completed_at
            )
            VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,$18,$19,$20,$21)
            "#,
        )
        .bind(req.id)
        .bind(req.client_id)
        .bind(req.collaborator_id)
        .bind(&req.category)
        .bind(task_json)
        .bind(&req.task_label)
        .bind(&req.description)
        .bind(&req.address)
        .bind(&req.coordinates)
        .bind(&req.neighborhood)
        .bind(&req.postal_code)
        .bind(req.lat)
        .bind(req.lng)
        .bind(urgency_tier_as_str(req.urgency_tier))
        .bind(req.force_urgent)
        .bind(req.quoted_price)
        .bind(req.status.as_str())
        .bind(&req.cancelled_reason)
        .bind(req.created_at)
        .bind(req.updated_at)
        .bind(req.completed_at)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn find_by_id(&self, id: Uuid) -> Result<Option<ServiceRequest>, sqlx::Error> {
        let row = sqlx::query("SELECT * FROM service_requests WHERE id = $1")
            .bind(id)
            .fetch_optional(&self.pool)
            .await?;
        match row {
            Some(r) => Ok(Some(row_to_service_request(&r)?)),
            None => Ok(None),
        }
    }

    pub async fn list_by_client(&self, client_id: Uuid) -> Result<Vec<ServiceRequest>, sqlx::Error> {
        let rows = sqlx::query(
            "SELECT * FROM service_requests WHERE client_id = $1 ORDER BY created_at DESC",
        )
        .bind(client_id)
        .fetch_all(&self.pool)
        .await?;
        rows.iter().map(row_to_service_request).collect()
    }

    pub async fn list_by_collaborator(
        &self,
        collaborator_id: Uuid,
    ) -> Result<Vec<ServiceRequest>, sqlx::Error> {
        let rows = sqlx::query(
            "SELECT * FROM service_requests WHERE collaborator_id = $1 ORDER BY updated_at DESC",
        )
        .bind(collaborator_id)
        .fetch_all(&self.pool)
        .await?;
        rows.iter().map(row_to_service_request).collect()
    }

    pub async fn list_open(&self, category: Option<&str>) -> Result<Vec<ServiceRequest>, sqlx::Error> {
        let rows = if let Some(cat) = category.filter(|c| !c.trim().is_empty() && *c != "all") {
            sqlx::query(
                r#"
                SELECT * FROM service_requests
                WHERE status IN ('pending', 'offered') AND category = $1
                ORDER BY force_urgent DESC, created_at DESC
                "#,
            )
            .bind(cat.trim())
            .fetch_all(&self.pool)
            .await?
        } else {
            sqlx::query(
                r#"
                SELECT * FROM service_requests
                WHERE status IN ('pending', 'offered')
                ORDER BY force_urgent DESC, created_at DESC
                "#,
            )
            .fetch_all(&self.pool)
            .await?
        };
        rows.iter().map(row_to_service_request).collect()
    }

    pub async fn update_status(
        &self,
        id: Uuid,
        status: ServiceStatus,
        cancelled_reason: Option<&str>,
    ) -> Result<Option<ServiceRequest>, sqlx::Error> {
        let now: DateTime<Utc> = Utc::now();
        let completed_at = if status == ServiceStatus::Completed {
            Some(now)
        } else {
            None
        };

        let row = sqlx::query(
            r#"
            UPDATE service_requests
            SET status = $2,
                cancelled_reason = COALESCE($3, cancelled_reason),
                updated_at = $4,
                completed_at = COALESCE($5, completed_at)
            WHERE id = $1
            RETURNING *
            "#,
        )
        .bind(id)
        .bind(status.as_str())
        .bind(cancelled_reason)
        .bind(now)
        .bind(completed_at)
        .fetch_optional(&self.pool)
        .await?;

        match row {
            Some(r) => Ok(Some(row_to_service_request(&r)?)),
            None => Ok(None),
        }
    }

    pub async fn create_offer(
        &self,
        offer: &ServiceOffer,
    ) -> Result<ServiceOffer, sqlx::Error> {
        let mut tx = self.pool.begin().await?;

        sqlx::query(
            r#"
            INSERT INTO service_offers (
                id, request_id, collaborator_id, proposed_price, message, eta_minutes, status, created_at
            )
            VALUES ($1,$2,$3,$4,$5,$6,$7,$8)
            ON CONFLICT (request_id, collaborator_id)
            DO UPDATE SET proposed_price = EXCLUDED.proposed_price,
                          message = EXCLUDED.message,
                          eta_minutes = EXCLUDED.eta_minutes,
                          status = 'pending',
                          created_at = EXCLUDED.created_at
            "#,
        )
        .bind(offer.id)
        .bind(offer.request_id)
        .bind(offer.collaborator_id)
        .bind(offer.proposed_price)
        .bind(&offer.message)
        .bind(offer.eta_minutes)
        .bind(offer.status.as_str())
        .bind(offer.created_at)
        .execute(&mut *tx)
        .await?;

        sqlx::query(
            r#"
            UPDATE service_requests
            SET status = 'offered', updated_at = $2
            WHERE id = $1 AND status = 'pending'
            "#,
        )
        .bind(offer.request_id)
        .bind(Utc::now())
        .execute(&mut *tx)
        .await?;

        let row = sqlx::query(
            r#"
            SELECT o.*, u.name AS collaborator_name
            FROM service_offers o
            JOIN collaborators c ON c.id = o.collaborator_id
            JOIN users u ON u.id = c.user_id
            WHERE o.request_id = $1 AND o.collaborator_id = $2
            "#,
        )
        .bind(offer.request_id)
        .bind(offer.collaborator_id)
        .fetch_one(&mut *tx)
        .await?;

        tx.commit().await?;
        row_to_offer(&row)
    }

    pub async fn list_offers(&self, request_id: Uuid) -> Result<Vec<ServiceOffer>, sqlx::Error> {
        let rows = sqlx::query(
            r#"
            SELECT o.*, u.name AS collaborator_name
            FROM service_offers o
            JOIN collaborators c ON c.id = o.collaborator_id
            JOIN users u ON u.id = c.user_id
            WHERE o.request_id = $1
            ORDER BY o.created_at ASC
            "#,
        )
        .bind(request_id)
        .fetch_all(&self.pool)
        .await?;
        rows.iter().map(row_to_offer).collect()
    }

    pub async fn accept_offer_atomic(
        &self,
        request_id: Uuid,
        offer_id: Uuid,
    ) -> Result<Option<ServiceRequest>, sqlx::Error> {
        let mut tx = self.pool.begin().await?;

        let offer_row = sqlx::query(
            "SELECT id, collaborator_id, proposed_price FROM service_offers WHERE id = $1 AND request_id = $2 AND status = 'pending'",
        )
        .bind(offer_id)
        .bind(request_id)
        .fetch_optional(&mut *tx)
        .await?;

        let Some(offer_row) = offer_row else {
            return Ok(None);
        };

        let collaborator_id: Uuid = offer_row.try_get("collaborator_id")?;
        let proposed_price: f64 = offer_row.try_get("proposed_price")?;

        sqlx::query("UPDATE service_offers SET status = 'accepted' WHERE id = $1")
            .bind(offer_id)
            .execute(&mut *tx)
            .await?;

        sqlx::query(
            "UPDATE service_offers SET status = 'rejected' WHERE request_id = $1 AND id <> $2 AND status = 'pending'",
        )
        .bind(request_id)
        .bind(offer_id)
        .execute(&mut *tx)
        .await?;

        let updated = sqlx::query(
            r#"
            UPDATE service_requests
            SET collaborator_id = $2,
                quoted_price = $3,
                status = 'assigned',
                updated_at = $4
            WHERE id = $1 AND status IN ('pending', 'offered')
            RETURNING *
            "#,
        )
        .bind(request_id)
        .bind(collaborator_id)
        .bind(proposed_price)
        .bind(Utc::now())
        .fetch_optional(&mut *tx)
        .await?;

        tx.commit().await?;
        match updated {
            Some(r) => Ok(Some(row_to_service_request(&r)?)),
            None => Ok(None),
        }
    }

    pub async fn has_offer_from_collaborator(
        &self,
        request_id: Uuid,
        collaborator_id: Uuid,
    ) -> Result<bool, sqlx::Error> {
        let row = sqlx::query(
            "SELECT 1 FROM service_offers WHERE request_id = $1 AND collaborator_id = $2 LIMIT 1",
        )
        .bind(request_id)
        .bind(collaborator_id)
        .fetch_optional(&self.pool)
        .await?;
        Ok(row.is_some())
    }

    pub async fn create_evidence(
        &self,
        evidence: &ServiceEvidence,
        file_path: &str,
    ) -> Result<(), sqlx::Error> {
        sqlx::query(
            r#"
            INSERT INTO service_evidence (id, request_id, uploaded_by, stage, file_path, caption, created_at)
            VALUES ($1,$2,$3,$4,$5,$6,$7)
            "#,
        )
        .bind(evidence.id)
        .bind(evidence.request_id)
        .bind(evidence.uploaded_by)
        .bind(evidence.stage.as_str())
        .bind(file_path)
        .bind(&evidence.caption)
        .bind(evidence.created_at)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn list_evidence(
        &self,
        request_id: Uuid,
    ) -> Result<Vec<ServiceEvidence>, sqlx::Error> {
        let rows = sqlx::query(
            "SELECT * FROM service_evidence WHERE request_id = $1 ORDER BY created_at ASC",
        )
        .bind(request_id)
        .fetch_all(&self.pool)
        .await?;
        rows.iter()
            .map(|r| row_to_evidence(r).map(|(e, _)| e))
            .collect()
    }

    pub async fn find_evidence_file(
        &self,
        request_id: Uuid,
        evidence_id: Uuid,
    ) -> Result<Option<(ServiceEvidence, String)>, sqlx::Error> {
        let row = sqlx::query(
            "SELECT * FROM service_evidence WHERE id = $1 AND request_id = $2",
        )
        .bind(evidence_id)
        .bind(request_id)
        .fetch_optional(&self.pool)
        .await?;
        match row {
            Some(r) => Ok(Some(row_to_evidence(&r)?)),
            None => Ok(None),
        }
    }
}
