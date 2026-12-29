use crate::application::api_structs::{
    ForgotPasswordRequest, MessageResponse, ResetPasswordRequest,
};
use crate::application::auth::{generate_reset_token, hash_reset_token};
use crate::domain::errors::{AccountError, AccountResult};
use crate::domain::user::User;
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
const GENERIC_FORGOT_PASSWORD_MSG: &str =
    "Si el correo está registrado, enviaremos instrucciones para restablecer tu contraseña.";

/// Puerto para enviar correos de recuperación de contraseña.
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
}

/// Implementación para desarrollo local que registra el enlace de recuperación en consola.
#[derive(Default)]
pub struct DevLogMailer;

impl PasswordResetMailer for DevLogMailer {
    fn send_reset_email<'a>(
        &'a self,
        to_email: &'a str,
        to_name: &'a str,
        reset_url: &'a str,
        ttl_minutes: i64,
    ) -> Pin<Box<dyn Future<Output = Result<(), String>> + Send + 'a>> {
        Box::pin(async move {
            println!(
                "📧 [DEV MAILER] Recuperación de contraseña para {} <{}> (vigencia {} min): {}",
                to_name, to_email, ttl_minutes, reset_url
            );
            Ok(())
        })
    }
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

    Ok((
        StatusCode::OK,
        Json(MessageResponse {
            message: "Contraseña actualizada correctamente. Ya puedes iniciar sesión.".to_string(),
        }),
    ))
}
