use crate::domain::pricing::UrgencyTier;
use crate::domain::tasks::BusinessTask;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

pub const MAX_EVIDENCE_SIZE_BYTES: usize = 10 * 1024 * 1024; // 10 MB

#[derive(Debug, Clone, Copy, Serialize, Deserialize, TS, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ServiceStatus {
    Pending,
    Offered,
    Assigned,
    EnRoute,
    InProgress,
    Completed,
    Cancelled,
}

impl ServiceStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Offered => "offered",
            Self::Assigned => "assigned",
            Self::EnRoute => "en_route",
            Self::InProgress => "in_progress",
            Self::Completed => "completed",
            Self::Cancelled => "cancelled",
        }
    }

    pub fn parse_str(s: &str) -> Option<Self> {
        match s.trim().to_lowercase().as_str() {
            "pending" => Some(Self::Pending),
            "offered" => Some(Self::Offered),
            "assigned" => Some(Self::Assigned),
            "en_route" => Some(Self::EnRoute),
            "in_progress" => Some(Self::InProgress),
            "completed" => Some(Self::Completed),
            "cancelled" => Some(Self::Cancelled),
            _ => None,
        }
    }

    /// Máquina de estados explícita para evitar saltos inválidos en una solicitud.
    pub fn can_transition_to(self, next: Self) -> bool {
        matches!(
            (self, next),
            (Self::Pending, Self::Offered)
                | (Self::Pending, Self::Assigned)
                | (Self::Pending, Self::Cancelled)
                | (Self::Offered, Self::Assigned)
                | (Self::Offered, Self::Cancelled)
                | (Self::Assigned, Self::EnRoute)
                | (Self::Assigned, Self::InProgress)
                | (Self::Assigned, Self::Cancelled)
                | (Self::EnRoute, Self::InProgress)
                | (Self::EnRoute, Self::Cancelled)
                | (Self::InProgress, Self::Completed)
                | (Self::InProgress, Self::Cancelled)
        )
    }

    pub fn is_open_for_offers(self) -> bool {
        matches!(self, Self::Pending | Self::Offered)
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, TS, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum OfferStatus {
    Pending,
    Accepted,
    Rejected,
    Withdrawn,
}

impl OfferStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Accepted => "accepted",
            Self::Rejected => "rejected",
            Self::Withdrawn => "withdrawn",
        }
    }

    pub fn parse_str(s: &str) -> Option<Self> {
        match s.trim().to_lowercase().as_str() {
            "pending" => Some(Self::Pending),
            "accepted" => Some(Self::Accepted),
            "rejected" => Some(Self::Rejected),
            "withdrawn" => Some(Self::Withdrawn),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, TS, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum EvidenceStage {
    Before,
    During,
    After,
}

impl EvidenceStage {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Before => "before",
            Self::During => "during",
            Self::After => "after",
        }
    }

    pub fn parse_str(s: &str) -> Option<Self> {
        match s.trim().to_lowercase().as_str() {
            "before" | "antes" => Some(Self::Before),
            "during" | "durante" => Some(Self::During),
            "after" | "despues" | "después" => Some(Self::After),
            _ => None,
        }
    }
}

/// Detecta extensión de imagen válida para evidencia fotográfica o portafolio (sin PDF).
pub fn detect_allowed_image_extension(bytes: &[u8]) -> Option<&'static str> {
    if bytes.len() >= 3 && bytes[0] == 0xFF && bytes[1] == 0xD8 && bytes[2] == 0xFF {
        return Some("jpg");
    }
    if bytes.len() >= 8 && bytes[..8] == [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A] {
        return Some("png");
    }
    if bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return Some("webp");
    }
    None
}

pub fn validate_request_text_fields(description: &str, address: &str) -> Result<(), String> {
    let desc = description.trim();
    if desc.len() < 8 {
        return Err("La descripción debe tener al menos 8 caracteres.".to_string());
    }
    if desc.len() > 2000 {
        return Err("La descripción no puede exceder 2000 caracteres.".to_string());
    }
    let addr = address.trim();
    if addr.len() < 6 {
        return Err("La dirección debe tener al menos 6 caracteres.".to_string());
    }
    if addr.len() > 500 {
        return Err("La dirección no puede exceder 500 caracteres.".to_string());
    }
    Ok(())
}

pub fn validate_offer_price(price: f64) -> Result<f64, String> {
    if !price.is_finite() || price <= 0.0 {
        return Err("El precio propuesto debe ser un monto válido mayor a 0.".to_string());
    }
    if price > 250_000.0 {
        return Err("El precio propuesto excede el límite permitido.".to_string());
    }
    Ok((price * 100.0).round() / 100.0)
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ServiceRequest {
    pub id: Uuid,
    pub client_id: Uuid,
    pub collaborator_id: Option<Uuid>,
    pub category: String,
    pub task: BusinessTask,
    pub task_label: String,
    pub description: String,
    pub address: String,
    pub coordinates: Option<String>,
    pub neighborhood: Option<String>,
    pub postal_code: Option<String>,
    pub lat: Option<f64>,
    pub lng: Option<f64>,
    pub urgency_tier: UrgencyTier,
    pub force_urgent: bool,
    pub quoted_price: f64,
    pub status: ServiceStatus,
    pub cancelled_reason: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub completed_at: Option<DateTime<Utc>>,
}

/// DTO minimizado para GET /api/requests/open (REQ-NET-05).
/// Oculta calle exacta, número exterior/interior y coordenadas antes de aceptar oferta.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct OpenServiceRequestSummary {
    pub id: Uuid,
    pub category: String,
    pub task: BusinessTask,
    pub task_label: String,
    pub description: String,
    pub zone_summary: String,
    pub neighborhood: Option<String>,
    pub postal_code: Option<String>,
    pub urgency_tier: UrgencyTier,
    pub force_urgent: bool,
    pub quoted_price: f64,
    pub status: ServiceStatus,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl From<ServiceRequest> for OpenServiceRequestSummary {
    fn from(r: ServiceRequest) -> Self {
        let zone_summary = match (&r.neighborhood, &r.postal_code) {
            (Some(n), Some(cp)) => format!("{} (C.P. {})", n, cp),
            (Some(n), None) => n.clone(),
            (None, Some(cp)) => format!("C.P. {}", cp),
            (None, None) => "Zona aproximada (dirección exacta al asignar)".to_string(),
        };
        Self {
            id: r.id,
            category: r.category,
            task: r.task,
            task_label: r.task_label,
            description: r.description,
            zone_summary,
            neighborhood: r.neighborhood,
            postal_code: r.postal_code,
            urgency_tier: r.urgency_tier,
            force_urgent: r.force_urgent,
            quoted_price: r.quoted_price,
            status: r.status,
            created_at: r.created_at,
            updated_at: r.updated_at,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ServiceOffer {
    pub id: Uuid,
    pub request_id: Uuid,
    pub collaborator_id: Uuid,
    pub collaborator_name: Option<String>,
    pub proposed_price: f64,
    pub message: Option<String>,
    pub eta_minutes: Option<i32>,
    pub status: OfferStatus,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ServiceEvidence {
    pub id: Uuid,
    pub request_id: Uuid,
    pub uploaded_by: Uuid,
    pub stage: EvidenceStage,
    pub caption: Option<String>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CreateServiceRequestPayload {
    pub task: BusinessTask,
    pub description: String,
    pub address: String,
    pub coordinates: Option<String>,
    pub neighborhood: Option<String>,
    pub postal_code: Option<String>,
    pub lat: Option<f64>,
    pub lng: Option<f64>,
    #[serde(default)]
    pub force_urgent: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CreateOfferPayload {
    pub proposed_price: f64,
    pub message: Option<String>,
    pub eta_minutes: Option<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct UpdateServiceStatusPayload {
    pub status: ServiceStatus,
    pub reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CancelServiceRequestPayload {
    pub reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ServiceRequestDetailResponse {
    pub request: ServiceRequest,
    pub offers: Vec<ServiceOffer>,
    pub evidence: Vec<ServiceEvidence>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_service_status_transitions() {
        assert!(ServiceStatus::Pending.can_transition_to(ServiceStatus::Offered));
        assert!(ServiceStatus::Offered.can_transition_to(ServiceStatus::Assigned));
        assert!(ServiceStatus::Assigned.can_transition_to(ServiceStatus::EnRoute));
        assert!(ServiceStatus::EnRoute.can_transition_to(ServiceStatus::InProgress));
        assert!(ServiceStatus::InProgress.can_transition_to(ServiceStatus::Completed));
        assert!(ServiceStatus::Pending.can_transition_to(ServiceStatus::Cancelled));

        assert!(!ServiceStatus::Completed.can_transition_to(ServiceStatus::Cancelled));
        assert!(!ServiceStatus::Cancelled.can_transition_to(ServiceStatus::Assigned));
        assert!(!ServiceStatus::Pending.can_transition_to(ServiceStatus::Completed));
    }

    #[test]
    fn test_validate_request_and_offer() {
        assert!(validate_request_text_fields("Fuga en tarja cocina", "Av. Reforma 123, CDMX").is_ok());
        assert!(validate_request_text_fields("corta", "Av. Reforma 123").is_err());
        assert!(validate_request_text_fields("Descripción válida", "123").is_err());
        assert_eq!(validate_offer_price(450.567).unwrap(), 450.57);
        assert!(validate_offer_price(0.0).is_err());
        assert!(validate_offer_price(-10.0).is_err());
    }

    #[test]
    fn test_detect_allowed_image_extension_rejects_pdf() {
        assert_eq!(detect_allowed_image_extension(&[0xFF, 0xD8, 0xFF, 0xE0]), Some("jpg"));
        assert_eq!(
            detect_allowed_image_extension(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]),
            Some("png")
        );
        assert_eq!(
            detect_allowed_image_extension(b"RIFF\x00\x00\x00\x00WEBP"),
            Some("webp")
        );
        assert_eq!(detect_allowed_image_extension(b"%PDF-1.7"), None);
    }
}
