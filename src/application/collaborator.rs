use crate::application::api_structs::{
    CollaboratorDetailResponse, CollaboratorStatusResponse, CreateBusinessRequest,
    DocumentUploadResponse, PendingCollaboratorSummary, PublicBusinessProfile,
    RejectCollaboratorRequest, UpdateFacilitiesRequest, VerifyCollaboratorRequest,
};
use crate::application::auth::AuthUser;
use crate::domain::bussines::Bussines;
use crate::domain::colaborator::{Colaborator, VerifyStatus};
use crate::domain::documentation::{
    detect_allowed_extension, ImageType, Writter, MAX_DOCUMENT_SIZE_BYTES,
};
use crate::domain::errors::{AccountError, AccountResult};
use crate::domain::user::{Rol, UserProfile};
use crate::repository::audit_repository::AuditLogRepository;
use crate::repository::bussines_repository::BussinesRepository;
use crate::repository::collaborator_repository::CollaboratorRepository;
use crate::repository::engagement_repository::EngagementRepository;
use crate::repository::user_repository::UserRepository;
use axum::extract::{Multipart, Path};
use axum::http::{header, HeaderValue, StatusCode};
use axum::response::IntoResponse;
use axum::{Extension, Json};
use uuid::Uuid;

/// Evita a nivel de motor que una cuenta Administrador se registre como colaborador.
async fn ensure_not_admin(auth: &AuthUser, user_repo: &UserRepository) -> AccountResult<()> {
    if auth.rol == Rol::Admin {
        return Err(AccountError::Forbidden(
            "Las cuentas de Administrador no pueden registrarse como colaborador.".to_string(),
        ));
    }
    if let Some(user) = user_repo
        .find_by_id(auth.user_id)
        .await
        .map_err(|_| AccountError::InternalError("Error verificando rol de usuario.".to_string()))?
    {
        if user.rol == Rol::Admin {
            return Err(AccountError::Forbidden(
                "Las cuentas de Administrador no pueden registrarse como colaborador.".to_string(),
            ));
        }
    }
    Ok(())
}

/// Handler para iniciar el proceso de onboarding como colaborador (Paso 1)
/// POST /api/collaborator/onboard
pub async fn onboard_collaborator_handler(
    auth: AuthUser,
    Extension(colab_repo): Extension<CollaboratorRepository>,
    Extension(user_repo): Extension<UserRepository>,
) -> AccountResult<impl IntoResponse> {
    ensure_not_admin(&auth, &user_repo).await?;

    // Verificamos si ya existe un perfil de colaborador para este usuario
    if let Some(existing) = colab_repo
        .find_by_user_id(auth.user_id)
        .await
        .map_err(|e| AccountError::InternalError(format!("Error consultando colaborador: {}", e)))?
    {
        return Ok((StatusCode::OK, Json(existing)));
    }

    // Si no existe, creamos la entidad con estado inicial BussinesLayout
    let mut new_colab = Colaborator::new(auth.user_id);
    new_colab.state = VerifyStatus::BussinesLayout;

    let created = colab_repo
        .create(&new_colab)
        .await
        .map_err(|e| AccountError::CollaboratorError(format!("No se pudo registrar como colaborador: {}", e)))?;

    Ok((StatusCode::CREATED, Json(created)))
}

/// Handler para consultar el estado actual del onboarding y perfil del colaborador
/// GET /api/collaborator/status
pub async fn get_collaborator_status_handler(
    auth: AuthUser,
    Extension(colab_repo): Extension<CollaboratorRepository>,
    Extension(business_repo): Extension<BussinesRepository>,
) -> AccountResult<impl IntoResponse> {
    let collaborator = colab_repo
        .find_by_user_id(auth.user_id)
        .await
        .map_err(|e| AccountError::InternalError(format!("Error consultando colaborador: {}", e)))?
        .ok_or_else(|| AccountError::CollaboratorError("No has iniciado el proceso de colaborador.".to_string()))?;

    let business = business_repo
        .find_by_colaborator_id(collaborator.id)
        .await
        .map_err(|e| AccountError::InternalError(format!("Error consultando negocio: {}", e)))?;

    let uploaded_documents = Writter::find_collaborator_documents(collaborator.id).await;
    let missing_documents = ImageType::missing_from(&uploaded_documents);

    Ok(Json(CollaboratorStatusResponse {
        collaborator,
        business,
        uploaded_documents,
        missing_documents,
    }))
}

/// Handler para registrar o actualizar los datos del negocio (Paso 2)
/// POST /api/collaborator/business
pub async fn register_business_handler(
    auth: AuthUser,
    Extension(colab_repo): Extension<CollaboratorRepository>,
    Extension(business_repo): Extension<BussinesRepository>,
    Extension(user_repo): Extension<UserRepository>,
    Json(payload): Json<CreateBusinessRequest>,
) -> AccountResult<impl IntoResponse> {
    ensure_not_admin(&auth, &user_repo).await?;

    let business_name = payload.name.trim().to_string();
    let business_address = payload.address.trim().to_string();
    if business_name.chars().count() < 2 {
        return Err(AccountError::BusinessError(
            "El nombre del negocio debe tener al menos 2 caracteres.".to_string(),
        ));
    }
    if business_address.chars().count() < 5 {
        return Err(AccountError::BusinessError(
            "La dirección del negocio debe tener al menos 5 caracteres.".to_string(),
        ));
    }

    let collaborator = colab_repo
        .find_by_user_id(auth.user_id)
        .await
        .map_err(|e| AccountError::InternalError(format!("Error consultando colaborador: {}", e)))?
        .ok_or_else(|| AccountError::CollaboratorError("Primero debes iniciar el onboarding de colaborador.".to_string()))?;

    let existing_business = business_repo
        .find_by_colaborator_id(collaborator.id)
        .await
        .map_err(|e| AccountError::InternalError(format!("Error consultando negocio: {}", e)))?;

    let clean_bio = payload
        .bio
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.chars().take(1000).collect::<String>());

    let business = match existing_business {
        Some(b) => {
            let services_json = sqlx::types::Json(payload.services);
            let next_bio = if payload.bio.is_some() {
                clean_bio.as_deref()
            } else {
                b.bio.as_deref()
            };
            let next_invoicing = payload.accepts_invoicing.unwrap_or(b.accepts_invoicing);
            business_repo
                .update_details(
                    b.id,
                    &business_name,
                    &business_address,
                    &payload.category,
                    &services_json,
                    payload.inventory.as_deref(),
                    next_bio,
                    next_invoicing,
                )
                .await
                .map_err(|e| AccountError::BusinessError(format!("Error actualizando negocio: {}", e)))?
        }
        None => {
            let mut new_b = Bussines::new(
                collaborator.id,
                business_name,
                business_address,
                payload.category,
                payload.services,
            );
            new_b.inventory = payload.inventory;
            new_b.bio = clean_bio;
            new_b.accepts_invoicing = payload.accepts_invoicing.unwrap_or(false);

            business_repo
                .create(&new_b)
                .await
                .map_err(|e| AccountError::BusinessError(format!("Error creando negocio: {}", e)))?
        }
    };

    // Si el colaborador estaba en UserOnly o BussinesLayout, avanzamos su estado a ScheduleLayout
    if collaborator.state == VerifyStatus::UserOnly || collaborator.state == VerifyStatus::BussinesLayout {
        colab_repo
            .update_state(collaborator.id, VerifyStatus::ScheduleLayout)
            .await
            .map_err(|e| AccountError::InternalError(format!("Error actualizando estado: {}", e)))?;
    }

    Ok((StatusCode::OK, Json(business)))
}

/// Handler para configurar horarios, transporte, cobertura y coordenadas (Paso 3)
/// PUT /api/collaborator/business/facilities
pub async fn update_facilities_handler(
    auth: AuthUser,
    Extension(colab_repo): Extension<CollaboratorRepository>,
    Extension(business_repo): Extension<BussinesRepository>,
    Extension(user_repo): Extension<UserRepository>,
    Json(payload): Json<UpdateFacilitiesRequest>,
) -> AccountResult<impl IntoResponse> {
    ensure_not_admin(&auth, &user_repo).await?;

    let collaborator = colab_repo
        .find_by_user_id(auth.user_id)
        .await
        .map_err(|e| AccountError::InternalError(format!("Error consultando colaborador: {}", e)))?
        .ok_or_else(|| AccountError::CollaboratorError("Colaborador no encontrado.".to_string()))?;

    let business = business_repo
        .find_by_colaborator_id(collaborator.id)
        .await
        .map_err(|e| AccountError::InternalError(format!("Error consultando negocio: {}", e)))?
        .ok_or_else(|| AccountError::BusinessError("Primero debes registrar los datos de tu negocio.".to_string()))?;

    // Validar horario estructurado si viene en la petición
    let (schedule_text, schedule_cfg_json) = match payload.schedule_config {
        Some(cfg) => {
            cfg.validate().map_err(AccountError::BusinessError)?;
            let summary = payload
                .schedule
                .clone()
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| cfg.to_summary_text());
            (Some(summary), Some(sqlx::types::Json(cfg)))
        }
        None => (
            payload.schedule.clone().filter(|s| !s.trim().is_empty()).or(business.schedule.clone()),
            business.schedule_config.clone(),
        ),
    };

    // Validar enum de transporte si viene en la petición
    let (transport_label, transport_type_str) = match payload.transport_type {
        Some(tt) => (Some(tt.label_es().to_string()), Some(tt.as_str().to_string())),
        None => (
            payload.transport.clone().filter(|s| !s.trim().is_empty()).or(business.transport.clone()),
            business.transport_type.clone(),
        ),
    };

    // Validar coordenadas / radio
    if let Some(lat) = payload.base_lat {
        if !(-90.0..=90.0).contains(&lat) {
            return Err(AccountError::BusinessError("Latitud base inválida.".to_string()));
        }
    }
    if let Some(lng) = payload.base_lng {
        if !(-180.0..=180.0).contains(&lng) {
            return Err(AccountError::BusinessError("Longitud base inválida.".to_string()));
        }
    }
    if let Some(radius) = payload.coverage_radius_km {
        if !(0.5..=200.0).contains(&radius) {
            return Err(AccountError::BusinessError(
                "El radio de cobertura debe estar entre 0.5 y 200 km.".to_string(),
            ));
        }
    }

    let base_lat = payload.base_lat.or(business.base_lat);
    let base_lng = payload.base_lng.or(business.base_lng);
    let coverage_radius_km = payload.coverage_radius_km.or(business.coverage_radius_km);
    let coords_text = match (base_lat, base_lng) {
        (Some(lat), Some(lng)) => Some(format!("{:.6}, {:.6}", lat, lng)),
        _ => payload.coordinates.clone().filter(|s| !s.trim().is_empty()).or(business.coordinates.clone()),
    };

    let exclude_unsafe_zones = payload.exclude_unsafe_zones.unwrap_or(business.exclude_unsafe_zones);

    let updated_business = business_repo
        .update_facilities(
            business.id,
            schedule_text.as_deref(),
            schedule_cfg_json.as_ref(),
            transport_label.as_deref(),
            transport_type_str.as_deref(),
            payload.coverage.as_deref().or(business.coverage.as_deref()),
            coords_text.as_deref(),
            exclude_unsafe_zones,
            base_lat,
            base_lng,
            coverage_radius_km,
        )
        .await
        .map_err(|e| AccountError::BusinessError(format!("Error actualizando facilidades: {}", e)))?;

    // Si estaba en ScheduleLayout, avanzamos a InformationLayout
    if collaborator.state == VerifyStatus::ScheduleLayout {
        colab_repo
            .update_state(collaborator.id, VerifyStatus::InformationLayout)
            .await
            .map_err(|e| AccountError::InternalError(format!("Error actualizando estado: {}", e)))?;
    }

    Ok(Json(updated_business))
}

/// Handler para subir documentos de verificación con multipart/form-data (Paso 4)
/// POST /api/collaborator/documents
pub async fn upload_document_handler(
    auth: AuthUser,
    Extension(colab_repo): Extension<CollaboratorRepository>,
    Extension(user_repo): Extension<UserRepository>,
    mut multipart: Multipart,
) -> AccountResult<impl IntoResponse> {
    ensure_not_admin(&auth, &user_repo).await?;

    let collaborator = colab_repo
        .find_by_user_id(auth.user_id)
        .await
        .map_err(|e| AccountError::InternalError(format!("Error consultando colaborador: {}", e)))?
        .ok_or_else(|| AccountError::CollaboratorError("Colaborador no encontrado.".to_string()))?;

    let mut doc_type_str: Option<String> = None;
    let mut file_bytes: Option<Vec<u8>> = None;

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| AccountError::DocumentError(format!("Error procesando multipart: {}", e)))?
    {
        let name = field.name().unwrap_or("").to_string();
        if name == "doc_type" || name == "type" {
            let text = field
                .text()
                .await
                .map_err(|e| AccountError::DocumentError(format!("Error leyendo tipo de documento: {}", e)))?;
            doc_type_str = Some(text);
        } else if name == "file" || name == "image" {
            let bytes = field
                .bytes()
                .await
                .map_err(|e| AccountError::DocumentError(format!("Error leyendo archivo: {}", e)))?;
            file_bytes = Some(bytes.to_vec());
        }
    }

    let doc_type_raw = doc_type_str.ok_or_else(|| {
        AccountError::DocumentError("Debe especificar el campo 'doc_type' (ine, carta_policia, comprobante_domicilio, selfie).".to_string())
    })?;

    let image_type = ImageType::parse_str(&doc_type_raw).ok_or_else(|| {
        AccountError::DocumentError(format!("Tipo de documento '{}' no soportado.", doc_type_raw))
    })?;

    let bytes = file_bytes.ok_or_else(|| {
        AccountError::DocumentError("Debe incluir el archivo binario en el campo 'file'.".to_string())
    })?;

    if bytes.is_empty() {
        return Err(AccountError::DocumentError(
            "El archivo subido está vacío.".to_string(),
        ));
    }

    if bytes.len() > MAX_DOCUMENT_SIZE_BYTES {
        return Err(AccountError::DocumentError(
            "El archivo supera el tamaño máximo permitido (10 MB).".to_string(),
        ));
    }

    // Validación real por magic bytes (no solo extensión declarada)
    let file_ext = detect_allowed_extension(&bytes).ok_or_else(|| {
        AccountError::DocumentError(
            "Formato de archivo no permitido o inválido. Use JPG, PNG, WEBP o PDF.".to_string(),
        )
    })?;

    // Guardamos en disco usando Writter (reemplaza versión previa del mismo tipo)
    let writter = Writter::new(collaborator.id);
    let saved_path = writter
        .save(image_type, file_ext, &bytes)
        .await
        .map_err(|e| AccountError::InternalError(format!("Error guardando archivo en disco: {}", e)))?;

    // Verificamos los 4 documentos requeridos antes de pasar a WaitingRevision
    // (permite subir documento por documento en distintas sesiones)
    let uploaded_docs = Writter::find_collaborator_documents(collaborator.id).await;
    let uploaded_documents = ImageType::uploaded_types(&uploaded_docs);
    let missing_documents = ImageType::missing_from(&uploaded_docs);
    let all_required_uploaded = missing_documents.is_empty();

    let next_state = if all_required_uploaded
        && !matches!(
            collaborator.state,
            VerifyStatus::OnRevision | VerifyStatus::Verified
        )
    {
        VerifyStatus::WaitingRevision
    } else {
        collaborator.state
    };

    if next_state != collaborator.state {
        colab_repo
            .record_review(collaborator.id, next_state, None, None)
            .await
            .map_err(|e| AccountError::InternalError(format!("Error actualizando estado: {}", e)))?;
    }

    Ok(Json(DocumentUploadResponse {
        image_type: image_type.as_str().to_string(),
        file_path: saved_path,
        current_state: next_state,
        uploaded_documents,
        missing_documents,
    }))
}

// ==============================================================================
// ENDPOINTS DE ADMINISTRACIÓN (AUDITORÍA, DOCUMENTOS, APROBACIÓN Y RECHAZO)
// ==============================================================================

/// Helper privado para validar que el usuario autenticado cuente con Rol::Admin
async fn ensure_admin(auth_user_id: Uuid, user_repo: &UserRepository) -> AccountResult<()> {
    let user = user_repo
        .find_by_id(auth_user_id)
        .await
        .map_err(|e| AccountError::InternalError(format!("Error consultando usuario: {}", e)))?
        .ok_or(AccountError::NotFound)?;

    if user.rol != Rol::Admin {
        return Err(AccountError::Forbidden("Requiere privilegios de Administrador.".to_string()));
    }

    Ok(())
}

/// Handler de administración para listar colaboradores pendientes de revisión con datos resumidos
/// GET /api/admin/collaborators/pending
pub async fn list_pending_collaborators_handler(
    auth: AuthUser,
    Extension(colab_repo): Extension<CollaboratorRepository>,
    Extension(user_repo): Extension<UserRepository>,
    Extension(business_repo): Extension<BussinesRepository>,
) -> AccountResult<impl IntoResponse> {
    ensure_admin(auth.user_id, &user_repo).await?;

    let pending_colabs = colab_repo
        .find_pending_review()
        .await
        .map_err(|e| AccountError::InternalError(format!("Error consultando pendientes: {}", e)))?;

    let mut summaries = Vec::new();
    for colab in pending_colabs {
        let user = user_repo.find_by_id(colab.user_id).await.unwrap_or(None);
        let business = business_repo.find_by_colaborator_id(colab.id).await.unwrap_or(None);

        summaries.push(PendingCollaboratorSummary {
            id: colab.id,
            user_id: colab.user_id,
            user_name: user.as_ref().map(|u| u.name.clone()).unwrap_or_else(|| "Desconocido".to_string()),
            user_email: user.as_ref().map(|u| u.email.clone()).unwrap_or_else(|| "".to_string()),
            state: colab.state,
            registrated_at: colab.registrated_at,
            business_name: business.as_ref().map(|b| b.name.clone()),
            business_category: business.as_ref().map(|b| b.category.clone()),
        });
    }

    Ok(Json(summaries))
}

/// Handler de administración para obtener el detalle completo de un colaborador (perfil + negocio + lista de documentos)
/// GET /api/admin/collaborators/:id
pub async fn get_collaborator_detail_handler(
    auth: AuthUser,
    Path(colab_id): Path<Uuid>,
    Extension(colab_repo): Extension<CollaboratorRepository>,
    Extension(user_repo): Extension<UserRepository>,
    Extension(business_repo): Extension<BussinesRepository>,
) -> AccountResult<impl IntoResponse> {
    ensure_admin(auth.user_id, &user_repo).await?;

    let collaborator = colab_repo
        .find_by_id(colab_id)
        .await
        .map_err(|e| AccountError::InternalError(format!("Error consultando colaborador: {}", e)))?
        .ok_or_else(|| AccountError::CollaboratorError("Colaborador no encontrado.".to_string()))?;

    let user = user_repo
        .find_by_id(collaborator.user_id)
        .await
        .map_err(|e| AccountError::InternalError(format!("Error consultando usuario: {}", e)))?
        .ok_or(AccountError::NotFound)?;

    let business = business_repo
        .find_by_colaborator_id(collaborator.id)
        .await
        .map_err(|e| AccountError::InternalError(format!("Error consultando negocio: {}", e)))?;

    // Buscamos los archivos físicos subidos a disco
    let documents = Writter::find_collaborator_documents(collaborator.id).await;

    Ok(Json(CollaboratorDetailResponse {
        collaborator,
        user: UserProfile::from(user),
        business,
        documents,
    }))
}

/// Handler de administración para descargar/ver el archivo físico de un documento subido
/// GET /api/admin/collaborators/:id/documents/:doc_type
pub async fn get_collaborator_document_file_handler(
    auth: AuthUser,
    Path((colab_id, doc_type_str)): Path<(Uuid, String)>,
    Extension(user_repo): Extension<UserRepository>,
    audit_opt: Option<Extension<AuditLogRepository>>,
) -> AccountResult<impl IntoResponse> {
    ensure_admin(auth.user_id, &user_repo).await?;

    let image_type = ImageType::parse_str(&doc_type_str).ok_or_else(|| {
        AccountError::DocumentError(format!("Tipo de documento '{}' no válido.", doc_type_str))
    })?;

    let file_path = Writter::find_document_file(colab_id, image_type)
        .await
        .ok_or_else(|| AccountError::NotFound)?;

    let bytes = tokio::fs::read(&file_path)
        .await
        .map_err(|e| AccountError::InternalError(format!("Error leyendo archivo de disco: {}", e)))?;

    let ext = file_path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("jpg")
        .to_lowercase();

    let mime_type = match ext.as_str() {
        "png" => "image/png",
        "webp" => "image/webp",
        "pdf" => "application/pdf",
        _ => "image/jpeg",
    };

    if let Some(Extension(audit)) = audit_opt {
        let target_id = colab_id.to_string();
        let _ = audit
            .record(
                Some(auth.user_id),
                Some("Admin"),
                "admin.kyc.viewed",
                Some("collaborator_document"),
                Some(&target_id),
                None,
                serde_json::json!({ "doc_type": image_type.as_str() }),
            )
            .await;
    }

    let content_type = HeaderValue::from_str(mime_type)
        .unwrap_or_else(|_| HeaderValue::from_static("application/octet-stream"));
    let disposition = HeaderValue::from_str(&format!(
        "inline; filename=\"{}.{}\"",
        image_type.as_str(),
        ext
    ))
    .unwrap_or_else(|_| HeaderValue::from_static("inline"));

    Ok((
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, content_type),
            (header::CONTENT_DISPOSITION, disposition),
            (header::X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff")),
            (header::CACHE_CONTROL, HeaderValue::from_static("no-store")),
        ],
        bytes,
    ))
}

async fn sync_user_role_after_review(
    user_repo: &UserRepository,
    user_id: Uuid,
    new_state: VerifyStatus,
) -> AccountResult<()> {
    let target_rol = match new_state {
        VerifyStatus::Verified => Some(Rol::Collaborator),
        VerifyStatus::Rejected => Some(Rol::Client),
        _ => None,
    };

    if let Some(rol) = target_rol {
        let user = user_repo
            .find_by_id(user_id)
            .await
            .map_err(|e| AccountError::InternalError(format!("Error consultando usuario: {}", e)))?;
        // Nunca degradamos o alteramos el rol de un Administrador
        if let Some(u) = user {
            if u.rol != Rol::Admin {
                user_repo
                    .update_rol(user_id, rol)
                    .await
                    .map_err(|e| {
                        AccountError::InternalError(format!(
                            "Error actualizando rol del usuario: {}",
                            e
                        ))
                    })?;
            }
        }
    }

    Ok(())
}

/// Handler de administración para verificar/cambiar el estado de un colaborador
/// POST /api/admin/collaborators/:id/verify
pub async fn verify_collaborator_handler(
    auth: AuthUser,
    Path(colab_id): Path<Uuid>,
    Extension(colab_repo): Extension<CollaboratorRepository>,
    Extension(user_repo): Extension<UserRepository>,
    audit_opt: Option<Extension<AuditLogRepository>>,
    Json(payload): Json<VerifyCollaboratorRequest>,
) -> AccountResult<impl IntoResponse> {
    ensure_admin(auth.user_id, &user_repo).await?;

    let updated_colab = colab_repo
        .record_review(colab_id, payload.state, Some(auth.user_id), None)
        .await
        .map_err(|e| AccountError::InternalError(format!("Error actualizando estado del colaborador: {}", e)))?
        .ok_or_else(|| AccountError::CollaboratorError("Colaborador no encontrado.".to_string()))?;

    sync_user_role_after_review(&user_repo, updated_colab.user_id, payload.state).await?;

    if let Some(Extension(audit)) = audit_opt {
        let target_id = colab_id.to_string();
        let _ = audit
            .record(
                Some(auth.user_id),
                Some("Admin"),
                "admin.collaborator.verified",
                Some("collaborator"),
                Some(&target_id),
                None,
                serde_json::json!({ "state": format!("{:?}", payload.state) }),
            )
            .await;
    }

    Ok(Json(updated_colab))
}

/// Endpoint directo para APROBAR / ACEPTAR a un colaborador
/// POST /api/admin/collaborators/:id/approve
pub async fn approve_collaborator_handler(
    auth: AuthUser,
    Path(colab_id): Path<Uuid>,
    Extension(colab_repo): Extension<CollaboratorRepository>,
    Extension(user_repo): Extension<UserRepository>,
    audit_opt: Option<Extension<AuditLogRepository>>,
) -> AccountResult<impl IntoResponse> {
    ensure_admin(auth.user_id, &user_repo).await?;

    let updated_colab = colab_repo
        .record_review(colab_id, VerifyStatus::Verified, Some(auth.user_id), None)
        .await
        .map_err(|e| AccountError::InternalError(format!("Error aprobando colaborador: {}", e)))?
        .ok_or_else(|| AccountError::CollaboratorError("Colaborador no encontrado.".to_string()))?;

    sync_user_role_after_review(&user_repo, updated_colab.user_id, VerifyStatus::Verified).await?;

    if let Some(Extension(audit)) = audit_opt {
        let target_id = colab_id.to_string();
        let _ = audit
            .record(
                Some(auth.user_id),
                Some("Admin"),
                "admin.collaborator.approved",
                Some("collaborator"),
                Some(&target_id),
                None,
                serde_json::json!({ "user_id": updated_colab.user_id.to_string() }),
            )
            .await;
    }

    Ok((StatusCode::OK, Json(updated_colab)))
}

/// Endpoint directo para RECHAZAR a un colaborador
/// POST /api/admin/collaborators/:id/reject
pub async fn reject_collaborator_handler(
    auth: AuthUser,
    Path(colab_id): Path<Uuid>,
    Extension(colab_repo): Extension<CollaboratorRepository>,
    Extension(user_repo): Extension<UserRepository>,
    audit_opt: Option<Extension<AuditLogRepository>>,
    payload: Option<Json<RejectCollaboratorRequest>>,
) -> AccountResult<impl IntoResponse> {
    ensure_admin(auth.user_id, &user_repo).await?;

    let reason = payload
        .as_ref()
        .and_then(|Json(req)| req.reason.as_deref());

    let updated_colab = colab_repo
        .record_review(colab_id, VerifyStatus::Rejected, Some(auth.user_id), reason)
        .await
        .map_err(|e| AccountError::InternalError(format!("Error rechazando colaborador: {}", e)))?
        .ok_or_else(|| AccountError::CollaboratorError("Colaborador no encontrado.".to_string()))?;

    sync_user_role_after_review(&user_repo, updated_colab.user_id, VerifyStatus::Rejected).await?;

    if let Some(Extension(audit)) = audit_opt {
        let target_id = colab_id.to_string();
        let _ = audit
            .record(
                Some(auth.user_id),
                Some("Admin"),
                "admin.collaborator.rejected",
                Some("collaborator"),
                Some(&target_id),
                None,
                serde_json::json!({ "reason": reason }),
            )
            .await;
    }

    Ok((StatusCode::OK, Json(updated_colab)))
}

/// GET /api/admin/audit-logs — Consulta de solo lectura de bitácora administrativa
pub async fn list_audit_logs_handler(
    auth: AuthUser,
    Extension(user_repo): Extension<UserRepository>,
    audit_opt: Option<Extension<AuditLogRepository>>,
) -> AccountResult<impl IntoResponse> {
    ensure_admin(auth.user_id, &user_repo).await?;
    let Some(Extension(audit)) = audit_opt else {
        return Ok(Json(Vec::<crate::repository::audit_repository::AuditLogEntry>::new()));
    };
    let entries = audit
        .list_recent(100)
        .await
        .map_err(|_| AccountError::InternalError("Error consultando bitácora de auditoría.".to_string()))?;
    Ok(Json(entries))
}

/// GET /api/collaborator/businesses — Lista los negocios del colaborador (preparado para 1..N negocios)
pub async fn list_my_businesses_handler(
    auth: AuthUser,
    Extension(colab_repo): Extension<CollaboratorRepository>,
    Extension(business_repo): Extension<BussinesRepository>,
) -> AccountResult<impl IntoResponse> {
    let colab = colab_repo
        .find_by_user_id(auth.user_id)
        .await
        .map_err(|_| AccountError::InternalError("Error consultando colaborador.".to_string()))?
        .ok_or(AccountError::NotFound)?;

    let list = business_repo
        .find_all_by_colaborator_id(colab.id)
        .await
        .map_err(|_| AccountError::InternalError("Error consultando negocios.".to_string()))?;

    Ok(Json(list))
}

/// GET /api/businesses/{id} — Perfil público y compartido del negocio (sin KYC ni PII privada)
pub async fn get_public_business_profile_handler(
    Path(business_id): Path<Uuid>,
    Extension(business_repo): Extension<BussinesRepository>,
    Extension(colab_repo): Extension<CollaboratorRepository>,
    Extension(user_repo): Extension<UserRepository>,
    Extension(eng_repo): Extension<EngagementRepository>,
) -> AccountResult<impl IntoResponse> {
    let business = business_repo
        .find_by_id(business_id)
        .await
        .map_err(|_| AccountError::InternalError("Error consultando negocio.".to_string()))?
        .ok_or(AccountError::NotFound)?;

    let colab = colab_repo
        .find_by_id(business.colaborator_id)
        .await
        .map_err(|_| AccountError::InternalError("Error consultando colaborador.".to_string()))?
        .ok_or(AccountError::NotFound)?;

    let owner = user_repo
        .find_by_id(colab.user_id)
        .await
        .map_err(|_| AccountError::InternalError("Error consultando dueño.".to_string()))?
        .ok_or(AccountError::NotFound)?;

    let reviews = eng_repo
        .list_reviews_for_collaborator(colab.id)
        .await
        .unwrap_or_default();
    let total_reviews = reviews.len() as i64;
    let average_rating = if total_reviews > 0 {
        reviews.iter().map(|r| r.rating as f64).sum::<f64>() / total_reviews as f64
    } else {
        0.0
    };

    let (completed_jobs_count, avg_response_minutes) = eng_repo
        .get_collaborator_business_metrics(colab.id)
        .await
        .unwrap_or((0, None));

    let owner_avatar_url = owner.avatar_path.as_ref().map(|_| {
        let v = owner
            .avatar_updated_at
            .map(|dt| dt.timestamp())
            .unwrap_or_else(|| owner.created_at.timestamp());
        format!("/api/users/{}/avatar?v={}", owner.id, v)
    });

    Ok(Json(PublicBusinessProfile {
        id: business.id,
        collaborator_id: colab.id,
        owner_user_id: owner.id,
        owner_name: owner.name,
        owner_avatar_url,
        member_since: colab.registrated_at,
        name: business.name,
        category: business.category,
        services: business.services.0,
        inventory: business.inventory,
        bio: business.bio,
        accepts_invoicing: business.accepts_invoicing,
        schedule: business.schedule,
        schedule_config: business.schedule_config.map(|j| j.0),
        transport: business.transport,
        transport_type: business.transport_type,
        coverage: business.coverage,
        exclude_unsafe_zones: business.exclude_unsafe_zones,
        base_lat: business.base_lat,
        base_lng: business.base_lng,
        coverage_radius_km: business.coverage_radius_km,
        is_verified: colab.state == VerifyStatus::Verified,
        average_rating,
        total_reviews,
        completed_jobs_count,
        avg_response_minutes,
    }))
}
