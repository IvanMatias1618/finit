use crate::domain::engagement::{
    PortfolioItem, RequestMessage, ServiceReview, SupportTicket, SupportTicketStatus,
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
            SELECT r.*, u.name AS client_name
            FROM service_reviews r
            JOIN users u ON u.id = r.client_id
            WHERE r.collaborator_id = $1
            ORDER BY r.created_at DESC
            "#,
        )
        .bind(collaborator_id)
        .fetch_all(&self.pool)
        .await?;
        rows.iter().map(row_to_review).collect()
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
            INSERT INTO support_tickets (id, user_id, request_id, subject, message, status, admin_reply, created_at, updated_at)
            VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9)
            "#,
        )
        .bind(ticket.id)
        .bind(ticket.user_id)
        .bind(ticket.request_id)
        .bind(&ticket.subject)
        .bind(&ticket.message)
        .bind(ticket.status.as_str())
        .bind(&ticket.admin_reply)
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
