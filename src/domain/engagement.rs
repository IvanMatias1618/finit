use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, TS, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum SupportTicketStatus {
    Open,
    InProgress,
    Resolved,
}

impl SupportTicketStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::InProgress => "in_progress",
            Self::Resolved => "resolved",
        }
    }

    pub fn parse_str(s: &str) -> Option<Self> {
        match s.trim().to_lowercase().as_str() {
            "open" => Some(Self::Open),
            "in_progress" => Some(Self::InProgress),
            "resolved" => Some(Self::Resolved),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct RequestMessage {
    pub id: Uuid,
    pub request_id: Uuid,
    pub sender_id: Uuid,
    pub sender_name: Option<String>,
    pub body: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SendMessagePayload {
    pub body: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ServiceReview {
    pub id: Uuid,
    pub request_id: Uuid,
    pub client_id: Uuid,
    pub client_name: Option<String>,
    pub collaborator_id: Uuid,
    pub rating: i16,
    pub comment: Option<String>,
    #[serde(default)]
    pub task_label: Option<String>,
    #[serde(default)]
    #[ts(type = "number")]
    pub helpful_count: i64,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ReviewHelpfulResponse {
    pub review_id: Uuid,
    pub helpful: bool,
    #[ts(type = "number")]
    pub helpful_count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ClientReview {
    pub id: Uuid,
    pub request_id: Uuid,
    pub collaborator_id: Uuid,
    pub client_id: Uuid,
    pub rating: i16,
    pub comment: Option<String>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct NotificationItem {
    pub id: String,
    pub kind: String,
    pub title: String,
    pub body: String,
    pub route: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CreateReviewPayload {
    pub rating: i16,
    pub comment: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CollaboratorReviewsResponse {
    pub collaborator_id: Uuid,
    pub average_rating: f64,
    pub total_reviews: usize,
    pub reviews: Vec<ServiceReview>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct PortfolioItem {
    pub id: Uuid,
    pub collaborator_id: Uuid,
    pub title: String,
    pub description: Option<String>,
    pub category: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SupportTicket {
    pub id: Uuid,
    pub user_id: Uuid,
    pub user_name: Option<String>,
    pub request_id: Option<Uuid>,
    pub subject: String,
    pub message: String,
    pub status: SupportTicketStatus,
    pub admin_reply: Option<String>,
    #[serde(default)]
    pub is_system: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CreateSupportTicketPayload {
    pub request_id: Option<Uuid>,
    pub subject: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ReplySupportTicketPayload {
    pub reply: String,
    pub status: SupportTicketStatus,
}

pub fn validate_message_body(body: &str) -> Result<String, String> {
    let trimmed = body.trim();
    if trimmed.is_empty() {
        return Err("El mensaje no puede estar vacío.".to_string());
    }
    if trimmed.len() > 2000 {
        return Err("El mensaje no puede exceder 2000 caracteres.".to_string());
    }
    Ok(trimmed.to_string())
}

pub fn validate_rating(rating: i16) -> Result<i16, String> {
    if !(1..=5).contains(&rating) {
        return Err("La calificación debe estar entre 1 y 5 estrellas.".to_string());
    }
    Ok(rating)
}

pub fn validate_support_ticket(subject: &str, message: &str) -> Result<(String, String), String> {
    let s = subject.trim();
    let m = message.trim();
    if s.len() < 4 || s.len() > 200 {
        return Err("El asunto debe tener entre 4 y 200 caracteres.".to_string());
    }
    if m.len() < 10 || m.len() > 3000 {
        return Err("El mensaje debe tener entre 10 y 3000 caracteres.".to_string());
    }
    Ok((s.to_string(), m.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_engagement_validations() {
        assert!(validate_message_body("Hola, ya voy en camino").is_ok());
        assert!(validate_message_body("   ").is_err());
        assert!(validate_rating(5).is_ok());
        assert!(validate_rating(0).is_err());
        assert!(validate_rating(6).is_err());
        assert!(validate_support_ticket("Duda pago", "Necesito ayuda con mi solicitud actual.").is_ok());
        assert!(validate_support_ticket("Hi", "Muy corto").is_err());
    }
}
