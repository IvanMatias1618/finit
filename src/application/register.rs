use crate::application::api_structs::{AuthResponse, RegisterRequest};
use crate::application::auth::generate_jwt_with_version;
use crate::application::password_reset::{
    issue_and_send_verification_email, PasswordResetMailer,
};
use crate::domain::errors::{AccountError, AccountResult};
use crate::domain::user::{User, UserProfile, CURRENT_TERMS_VERSION};
use crate::repository::email_verification_repository::EmailVerificationRepository;
use crate::repository::user_repository::UserRepository;
use axum::response::IntoResponse;
use axum::{extract::Json, Extension};
use std::sync::Arc;

#[axum::debug_handler]
pub async fn register_handler(
    Extension(repository): Extension<UserRepository>,
    verify_repo_opt: Option<Extension<EmailVerificationRepository>>,
    mailer_opt: Option<Extension<Arc<dyn PasswordResetMailer>>>,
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

    // Emitir token de verificación de correo (REQ-ID-01)
    if let (Some(Extension(verify_repo)), Some(Extension(mailer))) = (verify_repo_opt, mailer_opt) {
        if let Err(err) =
            issue_and_send_verification_email(&verify_repo, &mailer, &created_user).await
        {
            eprintln!("⚠️  Error enviando correo de verificación inicial: {}", err);
        }
    }

    let id_str = created_user.id.to_string();
    let rol = created_user.rol;
    let token = generate_jwt_with_version(&id_str, rol, created_user.token_version)?;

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
