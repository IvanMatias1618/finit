use crate::domain::bussines::{BusinessSchedule, Bussines, BussinesCategory, TransportType};
use crate::domain::colaborator::{Colaborator, VerifyStatus};
use crate::domain::documentation::{DocumentInfo, ImageType};
use crate::domain::tasks::BusinessTask;
use crate::domain::user::{Rol, UserProfile};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

// PAYLOADS

#[derive(Serialize, Deserialize, TS)]
#[ts(export)]
pub struct LoginRequest {
    pub email: String,
    pub password: String,
}

#[derive(Serialize, Deserialize, TS)]
#[ts(export)]
pub struct RegisterRequest {
    pub name: String,
    pub email: String,
    pub password: String,
    pub terms_accepted: bool,
}

#[derive(Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ForgotPasswordRequest {
    pub email: String,
}

#[derive(Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ResetPasswordRequest {
    pub token: String,
    pub new_password: String,
}

#[derive(Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ChangePasswordRequest {
    pub current_password: String,
    pub new_password: String,
}

#[derive(Serialize, Deserialize, TS)]
#[ts(export)]
pub struct VerifyEmailRequest {
    pub token: String,
}

#[derive(Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ResendVerificationRequest {
    pub email: String,
}

/// Datos iniciales del negocio para el onboarding del colaborador (Paso 2)
#[derive(Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CreateBusinessRequest {
    pub name: String,
    pub address: String,
    pub category: BussinesCategory,
    pub services: Vec<BusinessTask>,
    pub inventory: Option<String>,
    pub bio: Option<String>,
    #[serde(default)]
    pub accepts_invoicing: Option<bool>,
}

/// Horarios, transporte estructurado y cobertura (Paso 3 / Perfil de negocio)
#[derive(Serialize, Deserialize, TS)]
#[ts(export)]
pub struct UpdateFacilitiesRequest {
    pub schedule: Option<String>,
    pub schedule_config: Option<BusinessSchedule>,
    pub transport: Option<String>,
    pub transport_type: Option<TransportType>,
    pub coverage: Option<String>,
    pub coordinates: Option<String>,
    pub exclude_unsafe_zones: Option<bool>,
    pub base_lat: Option<f64>,
    pub base_lng: Option<f64>,
    pub coverage_radius_km: Option<f64>,
}

/// Solicitud de verificación/aprobación administrativa
#[derive(Serialize, Deserialize, TS)]
#[ts(export)]
pub struct VerifyCollaboratorRequest {
    pub state: VerifyStatus,
}

/// Solicitud de rechazo de colaborador por administración
#[derive(Serialize, Deserialize, TS)]
#[ts(export)]
pub struct RejectCollaboratorRequest {
    pub reason: Option<String>,
}

// RESPONSES

#[derive(Serialize, Deserialize, TS)]
#[ts(export)]
pub struct AuthResponse {
    pub token: String,
    pub user_id: String,
    pub rol: Rol,
    pub user: UserProfile,
}

#[derive(Serialize, Deserialize, TS)]
#[ts(export)]
pub struct MessageResponse {
    pub message: String,
}

#[derive(Serialize, Deserialize, TS)]
#[ts(export)]
pub struct HealthResponse {
    pub status: String,
    pub database: String,
}

/// Estado actual del onboarding y perfil del colaborador
#[derive(Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CollaboratorStatusResponse {
    pub collaborator: Colaborator,
    pub business: Option<Bussines>,
    pub uploaded_documents: Vec<DocumentInfo>,
    pub missing_documents: Vec<ImageType>,
}

/// Respuesta tras subir un documento de verificación
#[derive(Serialize, Deserialize, TS)]
#[ts(export)]
pub struct DocumentUploadResponse {
    pub image_type: String,
    pub file_path: String,
    pub current_state: VerifyStatus,
    pub uploaded_documents: Vec<ImageType>,
    pub missing_documents: Vec<ImageType>,
}

/// Resumen de colaborador en espera de revisión para el panel de administración
#[derive(Serialize, Deserialize, TS)]
#[ts(export)]
pub struct PendingCollaboratorSummary {
    pub id: Uuid,
    pub user_id: Uuid,
    pub user_name: String,
    pub user_email: String,
    pub state: VerifyStatus,
    pub registrated_at: DateTime<Utc>,
    pub business_name: Option<String>,
    pub business_category: Option<BussinesCategory>,
}

/// Detalle completo de un colaborador para auditoría y revisión de documentos
#[derive(Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CollaboratorDetailResponse {
    pub collaborator: Colaborator,
    pub user: UserProfile,
    pub business: Option<Bussines>,
    pub documents: Vec<DocumentInfo>,
}

/// Perfil público y compartido del negocio (sin datos privados ni KYC)
#[derive(Serialize, Deserialize, TS)]
#[ts(export)]
pub struct PublicBusinessProfile {
    pub id: Uuid,
    pub collaborator_id: Uuid,
    pub owner_user_id: Uuid,
    pub owner_name: String,
    pub owner_avatar_url: Option<String>,
    pub member_since: DateTime<Utc>,
    pub name: String,
    pub category: BussinesCategory,
    pub services: Vec<BusinessTask>,
    pub inventory: Option<String>,
    pub bio: Option<String>,
    pub accepts_invoicing: bool,
    pub schedule: Option<String>,
    pub schedule_config: Option<BusinessSchedule>,
    pub transport: Option<String>,
    pub transport_type: Option<String>,
    pub coverage: Option<String>,
    pub exclude_unsafe_zones: bool,
    pub base_lat: Option<f64>,
    pub base_lng: Option<f64>,
    pub coverage_radius_km: Option<f64>,
    pub is_verified: bool,
    pub average_rating: f64,
    #[ts(type = "number")]
    pub total_reviews: i64,
    #[ts(type = "number")]
    pub completed_jobs_count: i64,
    #[ts(type = "number | null")]
    pub avg_response_minutes: Option<i64>,
}
