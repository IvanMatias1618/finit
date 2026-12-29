use crate::application::api_structs::{AuthResponse, RegisterRequest};
use crate::application::auth::generate_jwt;
use crate::domain::errors::{AccountError, AccountResult};
use crate::domain::user::{User, UserProfile, CURRENT_TERMS_VERSION};
use crate::repository::user_repository::UserRepository;
use axum::response::IntoResponse;
use axum::{extract::Json, Extension};

#[axum::debug_handler]
pub async fn register_handler(
    Extension(repository): Extension<UserRepository>,
    Json(payload): Json<RegisterRequest>,
) -> AccountResult<impl IntoResponse> {
    if !payload.terms_accepted {
        return Err(AccountError::BadRequest(
            "Debes aceptar los términos, condiciones y aviso de privacidad para crear tu cuenta."
                .to_string(),
        ));
    }

    let normalized_email = User::normalize_email(&payload.email);

    let existing_user = repository
        .find_by_email(&normalized_email)
        .await
        .map_err(|_| AccountError::InternalError("Error consultando la base de datos.".to_string()))?;

    if existing_user.is_some() {
        return Err(AccountError::InvalidAccount(
            "Ya existe una cuenta registrada con este correo electrónico.".to_string(),
        ));
    }

    // Todo registro público inicia siempre como Rol::Client
    let new_user = User::new_with_terms(
        payload.name,
        payload.password,
        normalized_email,
        CURRENT_TERMS_VERSION,
    )
    .await?;

    let created_user = repository.create(&new_user).await.map_err(|_| {
        AccountError::InvalidAccount(
            "No se pudo completar el registro. Verifica si el correo ya existe.".to_string(),
        )
    })?;

    let id_str = created_user.id.to_string();
    let rol = created_user.rol;
    let token = generate_jwt(&id_str, rol)?;

    Ok((
        axum::http::StatusCode::CREATED,
        Json(AuthResponse {
            user_id: id_str,
            token,
            rol,
            user: UserProfile::from(created_user),
        }),
    ))
}
