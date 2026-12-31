use crate::application::api_structs::{AuthResponse, LoginRequest};
use crate::application::auth::{generate_jwt_with_version, AuthUser};
use crate::application::password_reset::require_email_verification;
use crate::domain::errors::{AccountError, AccountResult};
use crate::domain::user::{Rol, User, UserProfile};
use crate::repository::audit_repository::AuditLogRepository;
use crate::repository::user_repository::UserRepository;
use axum::response::IntoResponse;
use axum::{extract::Json, Extension};
use chrono::{Duration, Utc};

const INVALID_CREDENTIALS_MSG: &str = "Correo electrónico o contraseña incorrectos.";

#[axum::debug_handler]
pub async fn login_handler(
    Extension(repository): Extension<UserRepository>,
    audit_opt: Option<Extension<AuditLogRepository>>,
    Json(user_info): Json<LoginRequest>,
) -> AccountResult<impl IntoResponse> {
    let normalized_email = User::normalize_email(&user_info.email);

    let user_opt = repository
        .find_by_email(&normalized_email)
        .await
        .map_err(|_| AccountError::InternalError("Error consultando la base de datos.".to_string()))?;

    let user = match user_opt {
        Some(u) => u,
        // Mismo mensaje genérico para evitar enumeración de usuarios
        None => return Err(AccountError::LoginError(INVALID_CREDENTIALS_MSG.to_string())),
    };

    // Bloqueo temporal progresivo (REQ-NET-03)
    if let Some(locked_until) = user.locked_until {
        let now = Utc::now();
        if locked_until > now {
            let secs = (locked_until - now).num_seconds().max(1);
            let mins = ((secs + 59) / 60).max(1);
            if user.rol == Rol::Admin {
                if let Some(Extension(audit)) = audit_opt {
                    let id_str = user.id.to_string();
                    let _ = audit
                        .record(
                            Some(user.id),
                            Some("Admin"),
                            "admin.login.locked",
                            Some("user"),
                            Some(&id_str),
                            None,
                            serde_json::json!({ "retry_after_seconds": secs }),
                        )
                        .await;
                }
            }
            return Err(AccountError::TooManyRequests(format!(
                "Cuenta bloqueada temporalmente por múltiples intentos fallidos. Intenta de nuevo en {} min.",
                mins
            )));
        }
    }

    match user.verify_pass_async(user_info.password).await {
        Ok(true) => {
            if user.failed_login_attempts > 0 || user.locked_until.is_some() {
                let _ = repository.reset_failed_logins(user.id).await;
            }

            if require_email_verification() && user.email_verified_at.is_none() {
                return Err(AccountError::Forbidden(
                    "Debes verificar tu correo electrónico antes de iniciar sesión. Revisa tu bandeja o solicita un nuevo enlace."
                        .to_string(),
                ));
            }

            let id = user.id.to_string();
            let rol = user.rol;
            let token = generate_jwt_with_version(&id, rol, user.token_version)?;

            if rol == Rol::Admin {
                if let Some(Extension(audit)) = audit_opt {
                    let _ = audit
                        .record(
                            Some(user.id),
                            Some("Admin"),
                            "admin.login.success",
                            Some("user"),
                            Some(&id),
                            None,
                            serde_json::json!({}),
                        )
                        .await;
                }
            }

            Ok(Json(AuthResponse {
                user_id: id,
                token,
                rol,
                user: UserProfile::from(user),
            }))
        }
        Ok(false) | Err(AccountError::MissmatchedPassword) => {
            let new_attempts = user.failed_login_attempts.saturating_add(1);
            let locked_until = User::lockout_minutes_for_attempts(new_attempts)
                .map(|mins| Utc::now() + Duration::minutes(mins));
            let _ = repository
                .record_failed_login(user.id, new_attempts, locked_until)
                .await;

            if user.rol == Rol::Admin {
                if let Some(Extension(audit)) = audit_opt {
                    let id_str = user.id.to_string();
                    let _ = audit
                        .record(
                            Some(user.id),
                            Some("Admin"),
                            "admin.login.failed",
                            Some("user"),
                            Some(&id_str),
                            None,
                            serde_json::json!({ "failed_attempts": new_attempts }),
                        )
                        .await;
                }
            }
            Err(AccountError::LoginError(INVALID_CREDENTIALS_MSG.to_string()))
        }
        Err(err) => Err(err),
    }
}

/// GET /api/auth/me — Valida el JWT activo y devuelve el perfil real del usuario desde BD.
#[axum::debug_handler]
pub async fn me_handler(
    auth: AuthUser,
    Extension(repository): Extension<UserRepository>,
) -> AccountResult<impl IntoResponse> {
    let user = repository
        .find_by_id(auth.user_id)
        .await
        .map_err(|_| AccountError::InternalError("Error consultando la base de datos.".to_string()))?
        .ok_or_else(|| AccountError::Unauthorized("La sesión ya no es válida.".to_string()))?;

    let (avg, count) = repository
        .get_client_rating_summary(user.id)
        .await
        .unwrap_or((None, 0));
    let mut profile = UserProfile::from(user);
    profile.client_rating_avg = avg;
    profile.client_rating_count = count;

    Ok(Json(profile))
}
