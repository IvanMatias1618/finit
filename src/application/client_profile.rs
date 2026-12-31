use crate::application::api_structs::MessageResponse;
use crate::application::auth::AuthUser;
use crate::domain::client_profile::{
    normalize_optional_phone, validate_address_payload, SavedAddress, UpdateProfilePayload,
    UpsertAddressPayload, MAX_AVATAR_SIZE_BYTES,
};
use crate::domain::documentation::BASE_DOCS_PATH;
use crate::domain::errors::{AccountError, AccountResult};
use crate::domain::service_request::detect_allowed_image_extension;
use crate::domain::user::{User, UserProfile};
use crate::repository::client_repository::ClientProfileRepository;
use crate::repository::collaborator_repository::CollaboratorRepository;
use crate::repository::user_repository::UserRepository;
use axum::extract::{Multipart, Path};
use axum::http::{header, StatusCode};
use axum::response::IntoResponse;
use axum::{Extension, Json};
use chrono::Utc;
use std::path::PathBuf;
use tokio::fs;
use uuid::Uuid;

// ==============================================================================
// PERFIL EDITABLE (NOMBRE, TELÉFONO, AVATAR)
// ==============================================================================

/// PUT /api/profile
pub async fn update_profile_handler(
    auth: AuthUser,
    Extension(user_repo): Extension<UserRepository>,
    Json(payload): Json<UpdateProfilePayload>,
) -> AccountResult<impl IntoResponse> {
    let existing = user_repo
        .find_by_id(auth.user_id)
        .await
        .map_err(|_| AccountError::InternalError("Error consultando usuario.".to_string()))?
        .ok_or(AccountError::NotFound)?;

    let clean_name = match payload.name {
        Some(n) => User::validate_name(&n)?,
        None => existing.name,
    };

    let clean_phone = match payload.phone {
        Some(p) => normalize_optional_phone(Some(p))?,
        None => existing.phone,
    };

    let clean_prefs = match payload.preferences {
        Some(mut prefs) => {
            if let Some(ref t) = prefs.preferred_time {
                let norm = t.trim().to_lowercase();
                if matches!(norm.as_str(), "morning" | "afternoon" | "evening" | "any") {
                    prefs.preferred_time = Some(norm);
                } else {
                    prefs.preferred_time = Some("any".to_string());
                }
            }
            prefs
        }
        None => existing.preferences_json.0,
    };

    let updated = user_repo
        .update_profile_with_preferences(
            auth.user_id,
            &clean_name,
            clean_phone.as_deref(),
            &clean_prefs,
        )
        .await
        .map_err(|_| AccountError::InternalError("Error actualizando perfil.".to_string()))?
        .ok_or(AccountError::NotFound)?;

    let (avg, count) = user_repo
        .get_client_rating_summary(updated.id)
        .await
        .unwrap_or((None, 0));
    let mut profile = UserProfile::from(updated);
    profile.client_rating_avg = avg;
    profile.client_rating_count = count;

    Ok(Json(profile))
}

/// POST /api/profile/avatar — Sube o reemplaza la foto de perfil (JPG, PNG o WEBP <= 5 MB)
pub async fn upload_avatar_handler(
    auth: AuthUser,
    Extension(user_repo): Extension<UserRepository>,
    mut multipart: Multipart,
) -> AccountResult<impl IntoResponse> {
    let mut file_bytes: Option<Vec<u8>> = None;

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| AccountError::DocumentError(format!("Error leyendo formulario: {}", e)))?
    {
        if field.name() == Some("file") {
            let bytes = field
                .bytes()
                .await
                .map_err(|e| AccountError::DocumentError(format!("Error leyendo imagen: {}", e)))?;
            if bytes.len() > MAX_AVATAR_SIZE_BYTES {
                return Err(AccountError::DocumentError(
                    "La foto de perfil excede el límite de 5 MB.".to_string(),
                ));
            }
            file_bytes = Some(bytes.to_vec());
        }
    }

    let bytes = file_bytes
        .ok_or_else(|| AccountError::BadRequest("Debes adjuntar una imagen en 'file'.".to_string()))?;

    let ext = detect_allowed_image_extension(&bytes).ok_or_else(|| {
        AccountError::DocumentError("Formato no permitido. Usa JPG, PNG o WEBP.".to_string())
    })?;

    // Eliminar archivo anterior si existía
    if let Ok(Some(existing)) = user_repo.find_by_id(auth.user_id).await {
        if let Some(old_path) = existing.avatar_path {
            let _ = fs::remove_file(&old_path).await;
        }
    }

    let dir = PathBuf::from(BASE_DOCS_PATH)
        .join("avatars")
        .join(auth.user_id.to_string());
    fs::create_dir_all(&dir)
        .await
        .map_err(|e| AccountError::InternalError(format!("Error creando carpeta: {}", e)))?;

    let file_path = dir.join(format!("avatar.{}", ext));
    fs::write(&file_path, &bytes)
        .await
        .map_err(|e| AccountError::InternalError(format!("Error guardando avatar: {}", e)))?;

    let updated = user_repo
        .update_avatar(auth.user_id, Some(&file_path.to_string_lossy()))
        .await
        .map_err(|_| AccountError::InternalError("Error actualizando avatar en BD.".to_string()))?
        .ok_or(AccountError::NotFound)?;

    Ok(Json(UserProfile::from(updated)))
}

/// DELETE /api/profile/avatar
pub async fn delete_avatar_handler(
    auth: AuthUser,
    Extension(user_repo): Extension<UserRepository>,
) -> AccountResult<impl IntoResponse> {
    if let Ok(Some(existing)) = user_repo.find_by_id(auth.user_id).await {
        if let Some(old_path) = existing.avatar_path {
            let _ = fs::remove_file(&old_path).await;
        }
    }

    let updated = user_repo
        .update_avatar(auth.user_id, None)
        .await
        .map_err(|_| AccountError::InternalError("Error eliminando avatar.".to_string()))?
        .ok_or(AccountError::NotFound)?;

    Ok(Json(UserProfile::from(updated)))
}

/// GET /api/users/{id}/avatar — Foto pública de perfil
pub async fn get_user_avatar_handler(
    Path(user_id): Path<Uuid>,
    Extension(user_repo): Extension<UserRepository>,
) -> AccountResult<impl IntoResponse> {
    let user = user_repo
        .find_by_id(user_id)
        .await
        .map_err(|_| AccountError::InternalError("Error consultando usuario.".to_string()))?
        .ok_or(AccountError::NotFound)?;

    let file_path = user.avatar_path.ok_or(AccountError::NotFound)?;
    let bytes = fs::read(&file_path).await.map_err(|_| AccountError::NotFound)?;

    let content_type = match std::path::Path::new(&file_path)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase()
        .as_str()
    {
        "png" => "image/png",
        "webp" => "image/webp",
        _ => "image/jpeg",
    };

    Ok((
        [
            (header::CONTENT_TYPE, content_type),
            (header::CACHE_CONTROL, "public, max-age=300"),
        ],
        bytes,
    ))
}

// ==============================================================================
// DIRECCIONES GUARDADAS (CRUD)
// ==============================================================================

/// GET /api/addresses
pub async fn list_addresses_handler(
    auth: AuthUser,
    Extension(repo): Extension<ClientProfileRepository>,
) -> AccountResult<impl IntoResponse> {
    let items = repo
        .list_addresses(auth.user_id)
        .await
        .map_err(|_| AccountError::InternalError("Error consultando direcciones.".to_string()))?;
    Ok(Json(items))
}

/// POST /api/addresses
pub async fn create_address_handler(
    auth: AuthUser,
    Extension(repo): Extension<ClientProfileRepository>,
    Json(payload): Json<UpsertAddressPayload>,
) -> AccountResult<impl IntoResponse> {
    let clean = validate_address_payload(&payload)?;
    let now = Utc::now();
    let addr = SavedAddress {
        id: Uuid::new_v4(),
        user_id: auth.user_id,
        label: clean.label,
        address_line: clean.address_line,
        reference: clean.reference,
        postal_code: clean.postal_code,
        coordinates: clean.coordinates,
        is_default: clean.is_default.unwrap_or(false),
        created_at: now,
        updated_at: now,
    };

    let created = repo
        .create_address(&addr)
        .await
        .map_err(|_| AccountError::InternalError("Error guardando dirección.".to_string()))?;

    Ok((StatusCode::CREATED, Json(created)))
}

/// PUT /api/addresses/{id}
pub async fn update_address_handler(
    auth: AuthUser,
    Path(address_id): Path<Uuid>,
    Extension(repo): Extension<ClientProfileRepository>,
    Json(payload): Json<UpsertAddressPayload>,
) -> AccountResult<impl IntoResponse> {
    let clean = validate_address_payload(&payload)?;
    let updated = repo
        .update_address(
            address_id,
            auth.user_id,
            &clean.label,
            &clean.address_line,
            clean.reference.as_deref(),
            clean.postal_code.as_deref(),
            clean.coordinates.as_deref(),
            clean.is_default,
        )
        .await
        .map_err(|_| AccountError::InternalError("Error actualizando dirección.".to_string()))?
        .ok_or(AccountError::NotFound)?;

    Ok(Json(updated))
}

/// DELETE /api/addresses/{id}
pub async fn delete_address_handler(
    auth: AuthUser,
    Path(address_id): Path<Uuid>,
    Extension(repo): Extension<ClientProfileRepository>,
) -> AccountResult<impl IntoResponse> {
    let deleted = repo
        .delete_address(address_id, auth.user_id)
        .await
        .map_err(|_| AccountError::InternalError("Error eliminando dirección.".to_string()))?;

    if !deleted {
        return Err(AccountError::NotFound);
    }
    Ok(Json(MessageResponse {
        message: "Dirección eliminada.".to_string(),
    }))
}

// ==============================================================================
// EXPERTOS FAVORITOS
// ==============================================================================

/// GET /api/favorites
pub async fn list_favorites_handler(
    auth: AuthUser,
    Extension(repo): Extension<ClientProfileRepository>,
) -> AccountResult<impl IntoResponse> {
    let items = repo
        .list_favorites(auth.user_id)
        .await
        .map_err(|_| AccountError::InternalError("Error consultando favoritos.".to_string()))?;
    Ok(Json(items))
}

/// POST /api/favorites/{collaborator_id}
pub async fn add_favorite_handler(
    auth: AuthUser,
    Path(collaborator_id): Path<Uuid>,
    Extension(colab_repo): Extension<CollaboratorRepository>,
    Extension(repo): Extension<ClientProfileRepository>,
) -> AccountResult<impl IntoResponse> {
    let exists = colab_repo
        .find_by_id(collaborator_id)
        .await
        .map_err(|_| AccountError::InternalError("Error verificando colaborador.".to_string()))?;
    if exists.is_none() {
        return Err(AccountError::NotFound);
    }

    repo.add_favorite(auth.user_id, collaborator_id)
        .await
        .map_err(|_| AccountError::InternalError("Error guardando favorito.".to_string()))?;

    Ok((
        StatusCode::CREATED,
        Json(MessageResponse {
            message: "Experto agregado a favoritos.".to_string(),
        }),
    ))
}

/// DELETE /api/favorites/{collaborator_id}
pub async fn remove_favorite_handler(
    auth: AuthUser,
    Path(collaborator_id): Path<Uuid>,
    Extension(repo): Extension<ClientProfileRepository>,
) -> AccountResult<impl IntoResponse> {
    repo.remove_favorite(auth.user_id, collaborator_id)
        .await
        .map_err(|_| AccountError::InternalError("Error eliminando favorito.".to_string()))?;

    Ok(Json(MessageResponse {
        message: "Experto eliminado de favoritos.".to_string(),
    }))
}
