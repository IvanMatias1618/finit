use crate::application::api_structs::{
    AuthResponse, ChangePasswordRequest, ForgotPasswordRequest, MessageResponse,
    ResendVerificationRequest, ResetPasswordRequest, VerifyEmailRequest,
};
use crate::application::auth::{
    generate_jwt_with_version, generate_reset_token, hash_reset_token, is_production, AuthUser,
};
use crate::domain::errors::{AccountError, AccountResult};
use crate::domain::user::{User, UserProfile};
use crate::repository::audit_repository::AuditLogRepository;
use crate::repository::email_verification_repository::EmailVerificationRepository;
use crate::repository::password_reset_repository::PasswordResetRepository;
use crate::repository::user_repository::UserRepository;
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::{Extension, Json};
use chrono::{Duration, Utc};
use std::env;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

const DEFAULT_RESET_TTL_MINUTES: i64 = 30;
const EMAIL_VERIFICATION_TTL_HOURS: i64 = 24;
const EMAIL_VERIFICATION_COOLDOWN_SECS: i64 = 60;
const GENERIC_FORGOT_PASSWORD_MSG: &str =
    "Si el correo está registrado, enviaremos instrucciones para restablecer tu contraseña.";
const GENERIC_RESEND_VERIFICATION_MSG: &str =
    "Si la cuenta existe y aún no está verificada, enviaremos un nuevo enlace de verificación.";

/// Indica si se exige correo verificado para iniciar sesión (default: true en producción).
pub fn require_email_verification() -> bool {
    match env::var("REQUIRE_EMAIL_VERIFICATION") {
        Ok(v) => matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "true" | "yes"),
        Err(_) => is_production(),
    }
}

/// Puerto para enviar correos de recuperación de contraseña y verificación de correo.
/// En desarrollo se usa `DevLogMailer`; para producción ver
/// `tareasHumanas/correo-recuperacion/solicitud.md`.
pub trait PasswordResetMailer: Send + Sync {
    fn send_reset_email<'a>(
        &'a self,
        to_email: &'a str,
        to_name: &'a str,
        reset_url: &'a str,
        ttl_minutes: i64,
    ) -> Pin<Box<dyn Future<Output = Result<(), String>> + Send + 'a>>;

    fn send_verification_email<'a>(
        &'a self,
        _to_email: &'a str,
        _to_name: &'a str,
        _verify_url: &'a str,
        _ttl_hours: i64,
    ) -> Pin<Box<dyn Future<Output = Result<(), String>> + Send + 'a>> {
        Box::pin(async { Ok(()) })
    }
}

/// Implementación para desarrollo local que registra el enlace de recuperación en consola.
#[derive(Default)]
pub struct DevLogMailer;

/// Bloquea el uso de `DevLogMailer` en producción (REQ-INT-01 fail-fast).
pub fn validate_mailer_config_on_startup() -> Result<(), Box<dyn std::error::Error>> {
    if is_production() {
        let has_resend = env::var("RESEND_API_KEY")
            .map(|v| !v.trim().is_empty())
            .unwrap_or(false);
        if !has_resend {
            return Err(
                "RESEND_API_KEY es obligatorio cuando APP_ENV=production (DevLogMailer está prohibido en producción)."
                    .into(),
            );
        }
    }
    Ok(())
}

impl PasswordResetMailer for DevLogMailer {
    fn send_reset_email<'a>(
        &'a self,
        to_email: &'a str,
        to_name: &'a str,
        reset_url: &'a str,
        ttl_minutes: i64,
    ) -> Pin<Box<dyn Future<Output = Result<(), String>> + Send + 'a>> {
        Box::pin(async move {
            if is_production() {
                return Err(
                    "DevLogMailer está deshabilitado en producción; configura ResendMailer."
                        .to_string(),
                );
            }
            println!(
                "📧 [DEV MAILER] Recuperación de contraseña para {} <{}> (vigencia {} min): {}",
                to_name, to_email, ttl_minutes, reset_url
            );
            Ok(())
        })
    }

    fn send_verification_email<'a>(
        &'a self,
        to_email: &'a str,
        to_name: &'a str,
        verify_url: &'a str,
        ttl_hours: i64,
    ) -> Pin<Box<dyn Future<Output = Result<(), String>> + Send + 'a>> {
        Box::pin(async move {
            if is_production() {
                return Err(
                    "DevLogMailer está deshabilitado en producción; configura ResendMailer."
                        .to_string(),
                );
            }
            println!(
                "📧 [DEV MAILER] Verificación de correo para {} <{}> (vigencia {} h): {}",
                to_name, to_email, ttl_hours, verify_url
            );
            Ok(())
        })
    }
}

pub fn build_verification_url(raw_token: &str) -> String {
    let base = env::var("PUBLIC_APP_URL")
        .unwrap_or_else(|_| "http://localhost:5173".to_string());
    format!("{}/verify-email?token={}", base.trim_end_matches('/'), raw_token)
}

pub async fn issue_and_send_verification_email(
    verify_repo: &EmailVerificationRepository,
    mailer: &Arc<dyn PasswordResetMailer>,
    user: &User,
) -> Result<(), String> {
    let (raw_token, token_hash) = generate_reset_token();
    let expires_at = Utc::now() + Duration::hours(EMAIL_VERIFICATION_TTL_HOURS);
    verify_repo
        .create(user.id, &token_hash, expires_at)
        .await
        .map_err(|e| e.to_string())?;
    let verify_url = build_verification_url(&raw_token);
    mailer
        .send_verification_email(&user.email, &user.name, &verify_url, EMAIL_VERIFICATION_TTL_HOURS)
        .await
}

fn get_reset_ttl_minutes() -> i64 {
    env::var("PASSWORD_RESET_TTL_MINUTES")
        .ok()
        .and_then(|v| v.parse::<i64>().ok())
        .filter(|&v| v > 0 && v <= 24 * 60)
        .unwrap_or(DEFAULT_RESET_TTL_MINUTES)
}

fn build_reset_url(raw_token: &str) -> String {
    let base = env::var("PUBLIC_APP_URL")
        .unwrap_or_else(|_| "http://localhost:5173".to_string());
    format!("{}/reset-password?token={}", base.trim_end_matches('/'), raw_token)
}

/// POST /api/auth/forgot-password
/// Siempre responde 200 con mensaje genérico para evitar enumeración de usuarios.
#[axum::debug_handler]
pub async fn forgot_password_handler(
    Extension(user_repo): Extension<UserRepository>,
    Extension(reset_repo): Extension<PasswordResetRepository>,
    Extension(mailer): Extension<Arc<dyn PasswordResetMailer>>,
    Json(payload): Json<ForgotPasswordRequest>,
) -> AccountResult<impl IntoResponse> {
    let email = User::normalize_email(&payload.email);

    // Si la sintaxis no es válida, respondemos igual de forma genérica
    if User::validate_email(&email).is_err() {
        return Ok((
            StatusCode::OK,
            Json(MessageResponse {
                message: GENERIC_FORGOT_PASSWORD_MSG.to_string(),
            }),
        ));
    }

    let user_opt = user_repo
        .find_by_email(&email)
        .await
        .map_err(|_| AccountError::InternalError("Error consultando la base de datos.".to_string()))?;

    if let Some(user) = user_opt {
        let ttl_minutes = get_reset_ttl_minutes();
        let (raw_token, token_hash) = generate_reset_token();
        let expires_at = Utc::now() + Duration::minutes(ttl_minutes);

        reset_repo
            .create(user.id, &token_hash, expires_at)
            .await
            .map_err(|_| {
                AccountError::InternalError("No se pudo generar el token de recuperación.".to_string())
            })?;

        let reset_url = build_reset_url(&raw_token);
        if let Err(err) = mailer
            .send_reset_email(&user.email, &user.name, &reset_url, ttl_minutes)
            .await
        {
            eprintln!("⚠️  Error enviando correo de recuperación: {}", err);
        }
    }

    Ok((
        StatusCode::OK,
        Json(MessageResponse {
            message: GENERIC_FORGOT_PASSWORD_MSG.to_string(),
        }),
    ))
}

/// POST /api/auth/reset-password
#[axum::debug_handler]
pub async fn reset_password_handler(
    Extension(reset_repo): Extension<PasswordResetRepository>,
    audit_opt: Option<Extension<AuditLogRepository>>,
    Json(payload): Json<ResetPasswordRequest>,
) -> AccountResult<impl IntoResponse> {
    let raw_token = payload.token.trim();
    if raw_token.is_empty() {
        return Err(AccountError::BadRequest(
            "El token de recuperación es obligatorio.".to_string(),
        ));
    }

    User::validate_password(&payload.new_password)?;

    let token_hash = hash_reset_token(raw_token);
    let record = reset_repo
        .find_valid_by_hash(&token_hash)
        .await
        .map_err(|_| AccountError::InternalError("Error validando token de recuperación.".to_string()))?
        .ok_or_else(|| {
            AccountError::BadRequest(
                "El enlace de recuperación es inválido o ha expirado.".to_string(),
            )
        })?;

    let new_hash = User::hash_password_async(payload.new_password).await?;

    reset_repo
        .consume_token_and_update_password(record.id, record.user_id, &new_hash)
        .await
        .map_err(|_| {
            AccountError::BadRequest(
                "El enlace de recuperación es inválido o ya fue utilizado.".to_string(),
            )
        })?;

    if let Some(Extension(audit)) = audit_opt {
        let uid_str = record.user_id.to_string();
        let _ = audit
            .record(
                Some(record.user_id),
                None,
                "auth.password.reset",
                Some("user"),
                Some(&uid_str),
                None,
                serde_json::json!({}),
            )
            .await;
    }

    Ok((
        StatusCode::OK,
        Json(MessageResponse {
            message: "Contraseña actualizada correctamente. Ya puedes iniciar sesión.".to_string(),
        }),
    ))
}

/// POST /api/auth/change-password — Cambia contraseña autenticada e invalida JWTs previos
pub async fn change_password_handler(
    auth: AuthUser,
    Extension(user_repo): Extension<UserRepository>,
    audit_opt: Option<Extension<AuditLogRepository>>,
    Json(payload): Json<ChangePasswordRequest>,
) -> AccountResult<impl IntoResponse> {
    User::validate_password(&payload.new_password)?;

    let user = user_repo
        .find_by_id(auth.user_id)
        .await
        .map_err(|_| AccountError::InternalError("Error consultando usuario.".to_string()))?
        .ok_or(AccountError::NotFound)?;

    let current_ok = user.verify_pass_async(payload.current_password).await?;
    if !current_ok {
        return Err(AccountError::Unauthorized(
            "La contraseña actual es incorrecta.".to_string(),
        ));
    }

    let new_hash = User::hash_password_async(payload.new_password).await?;
    let updated = user_repo
        .update_password_hash(auth.user_id, &new_hash)
        .await
        .map_err(|_| AccountError::InternalError("Error actualizando contraseña.".to_string()))?
        .ok_or(AccountError::NotFound)?;

    let id_str = updated.id.to_string();
    let rol = updated.rol;
    let token = generate_jwt_with_version(&id_str, rol, updated.token_version)?;

    if let Some(Extension(audit)) = audit_opt {
        let role_str = format!("{:?}", rol);
        let _ = audit
            .record(
                Some(updated.id),
                Some(&role_str),
                "auth.password.changed",
                Some("user"),
                Some(&id_str),
                None,
                serde_json::json!({}),
            )
            .await;
    }

    Ok(Json(AuthResponse {
        user_id: id_str,
        token,
        rol,
        user: UserProfile::from(updated),
    }))
}

/// POST /api/auth/verify-email — Confirma un correo usando token SHA-256 de un solo uso.
#[axum::debug_handler]
pub async fn verify_email_handler(
    Extension(verify_repo): Extension<EmailVerificationRepository>,
    audit_opt: Option<Extension<AuditLogRepository>>,
    Json(payload): Json<VerifyEmailRequest>,
) -> AccountResult<impl IntoResponse> {
    let raw_token = payload.token.trim();
    if raw_token.is_empty() {
        return Err(AccountError::BadRequest(
            "El token de verificación es obligatorio.".to_string(),
        ));
    }

    let token_hash = hash_reset_token(raw_token);
    let record = verify_repo
        .find_valid_by_hash(&token_hash)
        .await
        .map_err(|_| AccountError::InternalError("Error validando token de verificación.".to_string()))?
        .ok_or_else(|| {
            AccountError::BadRequest(
                "El enlace de verificación es inválido o ha expirado.".to_string(),
            )
        })?;

    verify_repo
        .consume_and_verify_email(record.id, record.user_id)
        .await
        .map_err(|_| {
            AccountError::BadRequest(
                "El enlace de verificación es inválido o ya fue utilizado.".to_string(),
            )
        })?;

    if let Some(Extension(audit)) = audit_opt {
        let uid_str = record.user_id.to_string();
        let _ = audit
            .record(
                Some(record.user_id),
                None,
                "auth.email.verified",
                Some("user"),
                Some(&uid_str),
                None,
                serde_json::json!({}),
            )
            .await;
    }

    Ok((
        StatusCode::OK,
        Json(MessageResponse {
            message: "¡Correo verificado correctamente! Ya puedes iniciar sesión con normalidad.".to_string(),
        }),
    ))
}

/// POST /api/auth/resend-verification — Reenvía correo de verificación con cooldown y anti-enumeración.
#[axum::debug_handler]
pub async fn resend_verification_handler(
    Extension(user_repo): Extension<UserRepository>,
    Extension(verify_repo): Extension<EmailVerificationRepository>,
    Extension(mailer): Extension<Arc<dyn PasswordResetMailer>>,
    Json(payload): Json<ResendVerificationRequest>,
) -> AccountResult<impl IntoResponse> {
    let email = User::normalize_email(&payload.email);
    if User::validate_email(&email).is_err() {
        return Ok((
            StatusCode::OK,
            Json(MessageResponse {
                message: GENERIC_RESEND_VERIFICATION_MSG.to_string(),
            }),
        ));
    }

    if let Ok(Some(user)) = user_repo.find_by_email(&email).await {
        if user.email_verified_at.is_none() {
            let can_send = match verify_repo.last_created_at_for_user(user.id).await {
                Ok(Some(last)) => (Utc::now() - last).num_seconds() >= EMAIL_VERIFICATION_COOLDOWN_SECS,
                _ => true,
            };
            if can_send {
                if let Err(err) = issue_and_send_verification_email(&verify_repo, &mailer, &user).await {
                    eprintln!("⚠️  Error enviando correo de verificación: {}", err);
                }
            }
        }
    }

    Ok((
        StatusCode::OK,
        Json(MessageResponse {
            message: GENERIC_RESEND_VERIFICATION_MSG.to_string(),
        }),
    ))
}
