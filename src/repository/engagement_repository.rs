use crate::domain::engagement::{
    ClientReview, NotificationItem, PortfolioItem, RequestMessage, ServiceReview, SupportTicket,
    SupportTicketStatus,
};
use chrono::Utc;
use sqlx::postgres::PgRow;
use sqlx::{PgPool, Row};
use uuid::Uuid;

#[derive(Clone)]
pub struct EngagementRepository {
    pool: PgPool,
}

fn row_to_message(row: &PgRow) -> Result<RequestMessage, sqlx::Error> {
    Ok(RequestMessage {
        id: row.try_get("id")?,
        request_id: row.try_get("request_id")?,
        sender_id: row.try_get("sender_id")?,
        sender_name: row.try_get("sender_name").ok().flatten(),
        body: row.try_get("body")?,
        created_at: row.try_get("created_at")?,
    })
}

fn row_to_review(row: &PgRow) -> Result<ServiceReview, sqlx::Error> {
    Ok(ServiceReview {
        id: row.try_get("id")?,
        request_id: row.try_get("request_id")?,
        client_id: row.try_get("client_id")?,
        client_name: row.try_get("client_name").ok().flatten(),
        collaborator_id: row.try_get("collaborator_id")?,
        rating: row.try_get("rating")?,
        comment: row.try_get("comment")?,
        task_label: row.try_get("task_label").ok().flatten(),
        helpful_count: row.try_get("helpful_count").unwrap_or(0),
        created_at: row.try_get("created_at")?,
    })
}

fn row_to_portfolio(row: &PgRow) -> Result<(PortfolioItem, String), sqlx::Error> {
    let file_path: String = row.try_get("file_path")?;
    let item = PortfolioItem {
        id: row.try_get("id")?,
        collaborator_id: row.try_get("collaborator_id")?,
        title: row.try_get("title")?,
        description: row.try_get("description")?,
        category: row.try_get("category")?,
        created_at: row.try_get("created_at")?,
    };
    Ok((item, file_path))
}

fn row_to_ticket(row: &PgRow) -> Result<SupportTicket, sqlx::Error> {
    let status_raw: String = row.try_get("status")?;
    Ok(SupportTicket {
        id: row.try_get("id")?,
        user_id: row.try_get("user_id")?,
        user_name: row.try_get("user_name").ok().flatten(),
        request_id: row.try_get("request_id")?,
        subject: row.try_get("subject")?,
        message: row.try_get("message")?,
        status: SupportTicketStatus::parse_str(&status_raw).unwrap_or(SupportTicketStatus::Open),
        admin_reply: row.try_get("admin_reply")?,
        is_system: row.try_get("is_system").unwrap_or(false),
        created_at: row.try_get("created_at")?,
        updated_at: row.try_get("updated_at")?,
    })
}

impl EngagementRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    pub async fn create_message(&self, msg: &RequestMessage) -> Result<(), sqlx::Error> {
        sqlx::query(
            "INSERT INTO request_messages (id, request_id, sender_id, body, created_at) VALUES ($1,$2,$3,$4,$5)",
        )
        .bind(msg.id)
        .bind(msg.request_id)
        .bind(msg.sender_id)
        .bind(&msg.body)
        .bind(msg.created_at)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn list_messages(&self, request_id: Uuid) -> Result<Vec<RequestMessage>, sqlx::Error> {
        let rows = sqlx::query(
            r#"
            SELECT m.*, u.name AS sender_name
            FROM request_messages m
            JOIN users u ON u.id = m.sender_id
            WHERE m.request_id = $1
            ORDER BY m.created_at ASC
            "#,
        )
        .bind(request_id)
        .fetch_all(&self.pool)
        .await?;
        rows.iter().map(row_to_message).collect()
    }

    pub async fn create_review(&self, review: &ServiceReview) -> Result<(), sqlx::Error> {
        sqlx::query(
            r#"
            INSERT INTO service_reviews (id, request_id, client_id, collaborator_id, rating, comment, created_at)
            VALUES ($1,$2,$3,$4,$5,$6,$7)
            "#,
        )
        .bind(review.id)
        .bind(review.request_id)
        .bind(review.client_id)
        .bind(review.collaborator_id)
        .bind(review.rating)
        .bind(&review.comment)
        .bind(review.created_at)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn list_reviews_for_collaborator(
        &self,
        collaborator_id: Uuid,
    ) -> Result<Vec<ServiceReview>, sqlx::Error> {
        let rows = sqlx::query(
            r#"
            SELECT r.*,
                   u.name AS client_name,
                   sr.task_label AS task_label,
                   COALESCE((SELECT COUNT(*) FROM review_helpful_votes hv WHERE hv.review_id = r.id), 0)::bigint AS helpful_count
            FROM service_reviews r
            JOIN users u ON u.id = r.client_id
            LEFT JOIN service_requests sr ON sr.id = r.request_id
            WHERE r.collaborator_id = $1
            ORDER BY r.created_at DESC
            "#,
        )
        .bind(collaborator_id)
        .fetch_all(&self.pool)
        .await?;
        rows.iter().map(row_to_review).collect()
    }

    pub async fn toggle_review_helpful(
        &self,
        review_id: Uuid,
        user_id: Uuid,
    ) -> Result<Option<(bool, i64)>, sqlx::Error> {
        let exists: Option<(Uuid,)> =
            sqlx::query_as("SELECT id FROM service_reviews WHERE id = $1")
                .bind(review_id)
                .fetch_optional(&self.pool)
                .await?;
        if exists.is_none() {
            return Ok(None);
        }

        let deleted = sqlx::query(
            "DELETE FROM review_helpful_votes WHERE review_id = $1 AND user_id = $2",
        )
        .bind(review_id)
        .bind(user_id)
        .execute(&self.pool)
        .await?;

        let helpful = if deleted.rows_affected() > 0 {
            false
        } else {
            sqlx::query(
                "INSERT INTO review_helpful_votes (review_id, user_id) VALUES ($1, $2) ON CONFLICT DO NOTHING",
            )
            .bind(review_id)
            .bind(user_id)
            .execute(&self.pool)
            .await?;
            true
        };

        let count: (i64,) = sqlx::query_as(
            "SELECT COUNT(*)::bigint FROM review_helpful_votes WHERE review_id = $1",
        )
        .bind(review_id)
        .fetch_one(&self.pool)
        .await?;

        Ok(Some((helpful, count.0)))
    }

    pub async fn create_client_review(&self, review: &ClientReview) -> Result<(), sqlx::Error> {
        sqlx::query(
            r#"
            INSERT INTO client_reviews (id, request_id, collaborator_id, client_id, rating, comment, created_at)
            VALUES ($1, $2, $3, $4, $5, $6, $7)
            "#,
        )
        .bind(review.id)
        .bind(review.request_id)
        .bind(review.collaborator_id)
        .bind(review.client_id)
        .bind(review.rating)
        .bind(&review.comment)
        .bind(review.created_at)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn find_client_review_by_request(&self, request_id: Uuid) -> Result<bool, sqlx::Error> {
        let row: Option<(Uuid,)> =
            sqlx::query_as("SELECT id FROM client_reviews WHERE request_id = $1")
                .bind(request_id)
                .fetch_optional(&self.pool)
                .await?;
        Ok(row.is_some())
    }

    pub async fn get_collaborator_business_metrics(
        &self,
        collaborator_id: Uuid,
    ) -> Result<(i64, Option<i64>), sqlx::Error> {
        let completed: (i64,) = sqlx::query_as(
            "SELECT COUNT(*)::bigint FROM service_requests WHERE collaborator_id = $1 AND status = 'completed'",
        )
        .bind(collaborator_id)
        .fetch_one(&self.pool)
        .await?;

        let avg_resp: (Option<f64>,) = sqlx::query_as(
            r#"
            SELECT AVG(EXTRACT(EPOCH FROM (o.created_at - sr.created_at)) / 60.0)::double precision
            FROM service_offers o
            JOIN service_requests sr ON sr.id = o.request_id
            WHERE o.collaborator_id = $1
              AND o.created_at >= sr.created_at
            "#,
        )
        .bind(collaborator_id)
        .fetch_one(&self.pool)
        .await?;

        let mins = avg_resp.0.map(|v| v.round().max(1.0) as i64);
        Ok((completed.0, mins))
    }

    pub async fn list_notifications_for_user(
        &self,
        user_id: Uuid,
        is_admin: bool,
        collaborator_id: Option<Uuid>,
    ) -> Result<Vec<NotificationItem>, sqlx::Error> {
        let mut items: Vec<NotificationItem> = Vec::new();

        // Ofertas recibidas para el cliente
        let offers = sqlx::query(
            r#"
            SELECT o.id, o.request_id, o.proposed_price, o.created_at, sr.task_label
            FROM service_offers o
            JOIN service_requests sr ON sr.id = o.request_id
            WHERE sr.client_id = $1 AND o.status = 'pending'
            ORDER BY o.created_at DESC
            LIMIT 10
            "#,
        )
        .bind(user_id)
        .fetch_all(&self.pool)
        .await?;
        for r in offers {
            let oid: Uuid = r.try_get("id")?;
            let req_id: Uuid = r.try_get("request_id")?;
            let task: String = r.try_get("task_label")?;
            let price: f64 = r.try_get("proposed_price")?;
            let created_at = r.try_get("created_at")?;
            items.push(NotificationItem {
                id: format!("offer-{}", oid),
                kind: "offer".to_string(),
                title: "Nueva oferta recibida".to_string(),
                body: format!("{} — ${:.0} MXN", task, price),
                route: format!("/requests?id={}", req_id),
                created_at,
            });
        }

        // Respuestas de soporte al usuario
        let tickets = sqlx::query(
            r#"
            SELECT id, subject, updated_at
            FROM support_tickets
            WHERE user_id = $1 AND admin_reply IS NOT NULL AND is_system = FALSE
            ORDER BY updated_at DESC
            LIMIT 5
            "#,
        )
        .bind(user_id)
        .fetch_all(&self.pool)
        .await?;
        for r in tickets {
            let tid: Uuid = r.try_get("id")?;
            let subject: String = r.try_get("subject")?;
            let updated_at = r.try_get("updated_at")?;
            items.push(NotificationItem {
                id: format!("ticket-reply-{}", tid),
                kind: "support".to_string(),
                title: "Respuesta de soporte".to_string(),
                body: subject,
                route: "/support".to_string(),
                created_at: updated_at,
            });
        }

        // Trabajos asignados al colaborador
        if let Some(colab_id) = collaborator_id {
            let jobs = sqlx::query(
                r#"
                SELECT id, task_label, status, updated_at
                FROM service_requests
                WHERE collaborator_id = $1 AND status IN ('assigned', 'en_route', 'in_progress')
                ORDER BY updated_at DESC
                LIMIT 5
                "#,
            )
            .bind(colab_id)
            .fetch_all(&self.pool)
            .await?;
            for r in jobs {
                let rid: Uuid = r.try_get("id")?;
                let task: String = r.try_get("task_label")?;
                let st: String = r.try_get("status")?;
                let updated_at = r.try_get("updated_at")?;
                items.push(NotificationItem {
                    id: format!("job-{}", rid),
                    kind: "job".to_string(),
                    title: format!("Trabajo activo ({})", st),
                    body: task,
                    route: "/collaborator".to_string(),
                    created_at: updated_at,
                });
            }
        }

        // Alertas para Admin (colaboradores pendientes y tickets abiertos/AUTO)
        if is_admin {
            let pending = sqlx::query(
                "SELECT id, registrated_at FROM collaborators WHERE state = 'WaitingRevision' ORDER BY registrated_at DESC LIMIT 5",
            )
            .fetch_all(&self.pool)
            .await?;
            for r in pending {
                let cid: Uuid = r.try_get("id")?;
                let dt = r.try_get("registrated_at")?;
                items.push(NotificationItem {
                    id: format!("colab-pending-{}", cid),
                    kind: "admin_kyc".to_string(),
                    title: "Colaborador pendiente de revisión".to_string(),
                    body: "Revisa sus documentos KYC en el panel Admin.".to_string(),
                    route: "/admin".to_string(),
                    created_at: dt,
                });
            }

            let sys_tickets = sqlx::query(
                "SELECT id, subject, is_system, created_at FROM support_tickets WHERE status = 'open' ORDER BY created_at DESC LIMIT 5",
            )
            .fetch_all(&self.pool)
            .await?;
            for r in sys_tickets {
                let tid: Uuid = r.try_get("id")?;
                let subject: String = r.try_get("subject")?;
                let is_system: bool = r.try_get("is_system").unwrap_or(false);
                let dt = r.try_get("created_at")?;
                items.push(NotificationItem {
                    id: format!("admin-ticket-{}", tid),
                    kind: if is_system { "admin_alert" } else { "support" }.to_string(),
                    title: if is_system { "Alerta automática" } else { "Ticket de soporte abierto" }.to_string(),
                    body: subject,
                    route: "/admin".to_string(),
                    created_at: dt,
                });
            }
        }

        items.sort_by(|a, b| b.created_at.cmp(&a.created_at));
        items.truncate(20);
        Ok(items)
    }

    pub async fn find_review_by_request(
        &self,
        request_id: Uuid,
    ) -> Result<Option<ServiceReview>, sqlx::Error> {
        let row = sqlx::query(
            r#"
            SELECT r.*, u.name AS client_name
            FROM service_reviews r
            JOIN users u ON u.id = r.client_id
            WHERE r.request_id = $1
            "#,
        )
        .bind(request_id)
        .fetch_optional(&self.pool)
        .await?;
        match row {
            Some(r) => Ok(Some(row_to_review(&r)?)),
            None => Ok(None),
        }
    }

    pub async fn create_portfolio_item(
        &self,
        item: &PortfolioItem,
        file_path: &str,
    ) -> Result<(), sqlx::Error> {
        sqlx::query(
            r#"
            INSERT INTO portfolio_items (id, collaborator_id, title, description, category, file_path, created_at)
            VALUES ($1,$2,$3,$4,$5,$6,$7)
            "#,
        )
        .bind(item.id)
        .bind(item.collaborator_id)
        .bind(&item.title)
        .bind(&item.description)
        .bind(&item.category)
        .bind(file_path)
        .bind(item.created_at)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn list_portfolio(
        &self,
        collaborator_id: Uuid,
    ) -> Result<Vec<PortfolioItem>, sqlx::Error> {
        let rows = sqlx::query(
            "SELECT * FROM portfolio_items WHERE collaborator_id = $1 ORDER BY created_at DESC",
        )
        .bind(collaborator_id)
        .fetch_all(&self.pool)
        .await?;
        rows.iter()
            .map(|r| row_to_portfolio(r).map(|(item, _)| item))
            .collect()
    }

    pub async fn find_portfolio_file(
        &self,
        item_id: Uuid,
    ) -> Result<Option<(PortfolioItem, String)>, sqlx::Error> {
        let row = sqlx::query("SELECT * FROM portfolio_items WHERE id = $1")
            .bind(item_id)
            .fetch_optional(&self.pool)
            .await?;
        match row {
            Some(r) => Ok(Some(row_to_portfolio(&r)?)),
            None => Ok(None),
        }
    }

    pub async fn create_ticket(&self, ticket: &SupportTicket) -> Result<(), sqlx::Error> {
        sqlx::query(
            r#"
            INSERT INTO support_tickets (id, user_id, request_id, subject, message, status, admin_reply, is_system, created_at, updated_at)
            VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10)
            ON CONFLICT (request_id) WHERE is_system = TRUE AND request_id IS NOT NULL DO NOTHING
            "#,
        )
        .bind(ticket.id)
        .bind(ticket.user_id)
        .bind(ticket.request_id)
        .bind(&ticket.subject)
        .bind(&ticket.message)
        .bind(ticket.status.as_str())
        .bind(&ticket.admin_reply)
        .bind(ticket.is_system)
        .bind(ticket.created_at)
        .bind(ticket.updated_at)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn list_tickets_by_user(&self, user_id: Uuid) -> Result<Vec<SupportTicket>, sqlx::Error> {
        let rows = sqlx::query(
            r#"
            SELECT t.*, u.name AS user_name
            FROM support_tickets t
            JOIN users u ON u.id = t.user_id
            WHERE t.user_id = $1
            ORDER BY t.created_at DESC
            "#,
        )
        .bind(user_id)
        .fetch_all(&self.pool)
        .await?;
        rows.iter().map(row_to_ticket).collect()
    }

    pub async fn list_all_tickets(&self) -> Result<Vec<SupportTicket>, sqlx::Error> {
        let rows = sqlx::query(
            r#"
            SELECT t.*, u.name AS user_name
            FROM support_tickets t
            JOIN users u ON u.id = t.user_id
            ORDER BY CASE WHEN t.status = 'open' THEN 0 WHEN t.status = 'in_progress' THEN 1 ELSE 2 END,
                     t.created_at DESC
            "#,
        )
        .fetch_all(&self.pool)
        .await?;
        rows.iter().map(row_to_ticket).collect()
    }

    pub async fn reply_ticket(
        &self,
        ticket_id: Uuid,
        reply: &str,
        status: SupportTicketStatus,
    ) -> Result<Option<SupportTicket>, sqlx::Error> {
        let row = sqlx::query(
            r#"
            UPDATE support_tickets
            SET admin_reply = $2, status = $3, updated_at = $4
            WHERE id = $1
            RETURNING *, (SELECT name FROM users WHERE id = support_tickets.user_id) AS user_name
            "#,
        )
        .bind(ticket_id)
        .bind(reply)
        .bind(status.as_str())
        .bind(Utc::now())
        .fetch_optional(&self.pool)
        .await?;
        match row {
            Some(r) => Ok(Some(row_to_ticket(&r)?)),
            None => Ok(None),
        }
    }
}
