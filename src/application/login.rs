use crate::application::api_structs::{AuthResponse, LoginRequest};
use crate::application::auth::{generate_jwt, AuthUser};
use crate::domain::errors::{AccountError, AccountResult};
use crate::domain::user::{User, UserProfile};
use crate::repository::user_repository::UserRepository;
use axum::response::IntoResponse;
use axum::{extract::Json, Extension};

const INVALID_CREDENTIALS_MSG: &str = "Correo electrónico o contraseña incorrectos.";

#[axum::debug_handler]
pub async fn login_handler(
    Extension(repository): Extension<UserRepository>,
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

    match user.verify_pass_async(user_info.password).await {
        Ok(true) => {
            let id = user.id.to_string();
            let rol = user.rol;
            let token = generate_jwt(&id, rol)?;

            Ok(Json(AuthResponse {
                user_id: id,
                token,
                rol,
                user: UserProfile::from(user),
            }))
        }
        Ok(false) | Err(AccountError::MissmatchedPassword) => {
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

    Ok(Json(UserProfile::from(user)))
}
