use crate::application::auth::AuthUser;
use crate::application::catalog::build_catalog_entries;
use crate::domain::colaborator::VerifyStatus;
use crate::domain::documentation::BASE_DOCS_PATH;
use crate::domain::errors::{AccountError, AccountResult};
use crate::domain::pricing::OkupoClickQuote;
use crate::domain::service_request::{
    detect_allowed_image_extension, validate_offer_price, validate_request_text_fields,
    CancelServiceRequestPayload, CreateOfferPayload, CreateServiceRequestPayload, EvidenceStage,
    OfferStatus, ServiceEvidence, ServiceOffer, ServiceRequest, ServiceRequestDetailResponse,
    ServiceStatus, UpdateServiceStatusPayload, MAX_EVIDENCE_SIZE_BYTES,
};
use crate::domain::user::Rol;
use crate::repository::collaborator_repository::CollaboratorRepository;
use crate::repository::service_request_repository::ServiceRequestRepository;
use crate::repository::user_repository::UserRepository;
use axum::extract::{Multipart, Path, Query};
use axum::http::{header, StatusCode};
use axum::response::IntoResponse;
use axum::{Extension, Json};
use chrono::Utc;
use serde::Deserialize;
use std::path::PathBuf;
use tokio::fs;
use uuid::Uuid;

#[derive(Debug, Deserialize)]
pub struct OpenRequestsQuery {
    pub category: Option<String>,
}

async fn is_admin(user_repo: &UserRepository, auth: &AuthUser) -> AccountResult<bool> {
    if auth.rol != Rol::Admin {
        return Ok(false);
    }
    let user = user_repo
        .find_by_id(auth.user_id)
        .await
        .map_err(|_| AccountError::InternalError("Error verificando permisos.".to_string()))?;
    Ok(matches!(user, Some(u) if u.rol == Rol::Admin))
}

async fn can_view_request(
    auth: &AuthUser,
    req: &ServiceRequest,
    user_repo: &UserRepository,
    colab_repo: &CollaboratorRepository,
    req_repo: &ServiceRequestRepository,
) -> AccountResult<bool> {
    if req.client_id == auth.user_id {
        return Ok(true);
    }
    if is_admin(user_repo, auth).await? {
        return Ok(true);
    }
    if let Some(colab) = colab_repo
        .find_by_user_id(auth.user_id)
        .await
        .map_err(|_| AccountError::InternalError("Error consultando colaborador.".to_string()))?
    {
        if req.collaborator_id == Some(colab.id) {
            return Ok(true);
        }
        if colab.state == VerifyStatus::Verified && req.status.is_open_for_offers() {
            return Ok(true);
        }
        if req_repo
            .has_offer_from_collaborator(req.id, colab.id)
            .await
            .map_err(|_| AccountError::InternalError("Error consultando ofertas.".to_string()))?
        {
            return Ok(true);
        }
    }
    Ok(false)
}

async fn can_participate_in_request(
    auth: &AuthUser,
    req: &ServiceRequest,
    user_repo: &UserRepository,
    colab_repo: &CollaboratorRepository,
) -> AccountResult<bool> {
    if req.client_id == auth.user_id {
        return Ok(true);
    }
    if is_admin(user_repo, auth).await? {
        return Ok(true);
    }
    if let Some(colab_id) = req.collaborator_id {
        if let Some(colab) = colab_repo
            .find_by_user_id(auth.user_id)
            .await
            .map_err(|_| AccountError::InternalError("Error consultando colaborador.".to_string()))?
        {
            return Ok(colab.id == colab_id);
        }
    }
    Ok(false)
}

/// POST /api/requests — Crea una solicitud cotizada en servidor (fuente única de verdad)
pub async fn create_service_request_handler(
    auth: AuthUser,
    Extension(req_repo): Extension<ServiceRequestRepository>,
    Json(payload): Json<CreateServiceRequestPayload>,
) -> AccountResult<impl IntoResponse> {
    validate_request_text_fields(&payload.description, &payload.address)
        .map_err(AccountError::BadRequest)?;

    let (_, catalog_tasks) = build_catalog_entries();
    let catalog_entry = catalog_tasks.iter().find(|t| t.task == payload.task);
    let (category, task_label) = match catalog_entry {
        Some(item) => (item.category_key.clone(), item.label.clone()),
        None => ("general".to_string(), format!("{:?}", payload.task)),
    };

    let quote = OkupoClickQuote::quote(payload.task.clone(), payload.force_urgent);
    let now = Utc::now();

    let service_request = ServiceRequest {
        id: Uuid::new_v4(),
        client_id: auth.user_id,
        collaborator_id: None,
        category,
        task: payload.task,
        task_label,
        description: payload.description.trim().to_string(),
        address: payload.address.trim().to_string(),
        coordinates: payload
            .coordinates
            .map(|c| c.trim().to_string())
            .filter(|c| !c.is_empty()),
        urgency_tier: quote.tier,
        force_urgent: payload.force_urgent,
        quoted_price: quote.unit_price,
        status: ServiceStatus::Pending,
        cancelled_reason: None,
        created_at: now,
        updated_at: now,
        completed_at: None,
    };

    req_repo
        .create_request(&service_request)
        .await
        .map_err(|e| AccountError::InternalError(format!("Error guardando solicitud: {}", e)))?;

    Ok((StatusCode::CREATED, Json(service_request)))
}

/// GET /api/requests/mine — Lista las solicitudes creadas por el cliente autenticado
pub async fn list_my_requests_handler(
    auth: AuthUser,
    Extension(req_repo): Extension<ServiceRequestRepository>,
) -> AccountResult<impl IntoResponse> {
    let requests = req_repo
        .list_by_client(auth.user_id)
        .await
        .map_err(|_| AccountError::InternalError("Error consultando tus solicitudes.".to_string()))?;
    Ok(Json(requests))
}

/// GET /api/requests/open — Lista solicitudes abiertas para colaboradores verificados o Admin
pub async fn list_open_requests_handler(
    auth: AuthUser,
    Extension(user_repo): Extension<UserRepository>,
    Extension(colab_repo): Extension<CollaboratorRepository>,
    Extension(req_repo): Extension<ServiceRequestRepository>,
    Query(query): Query<OpenRequestsQuery>,
) -> AccountResult<impl IntoResponse> {
    let allowed = if is_admin(&user_repo, &auth).await? {
        true
    } else {
        matches!(
            colab_repo.find_by_user_id(auth.user_id).await.map_err(|_| {
                AccountError::InternalError("Error consultando colaborador.".to_string())
            })?,
            Some(c) if c.state == VerifyStatus::Verified
        )
    };

    if !allowed {
        return Err(AccountError::Forbidden(
            "Solo colaboradores verificados pueden ver solicitudes abiertas.".to_string(),
        ));
    }

    let requests = req_repo
        .list_open(query.category.as_deref())
        .await
        .map_err(|_| AccountError::InternalError("Error consultando solicitudes abiertas.".to_string()))?;
    Ok(Json(requests))
}

/// GET /api/collaborator/requests — Trabajos asignados al colaborador autenticado
pub async fn list_collaborator_requests_handler(
    auth: AuthUser,
    Extension(colab_repo): Extension<CollaboratorRepository>,
    Extension(req_repo): Extension<ServiceRequestRepository>,
) -> AccountResult<impl IntoResponse> {
    let colab = colab_repo
        .find_by_user_id(auth.user_id)
        .await
        .map_err(|_| AccountError::InternalError("Error consultando colaborador.".to_string()))?
        .ok_or_else(|| AccountError::Forbidden("No tienes perfil de colaborador.".to_string()))?;

    let requests = req_repo
        .list_by_collaborator(colab.id)
        .await
        .map_err(|_| AccountError::InternalError("Error consultando trabajos asignados.".to_string()))?;
    Ok(Json(requests))
}

/// GET /api/requests/{id} — Detalle completo con ofertas y evidencia
pub async fn get_service_request_detail_handler(
    auth: AuthUser,
    Path(id): Path<Uuid>,
    Extension(user_repo): Extension<UserRepository>,
    Extension(colab_repo): Extension<CollaboratorRepository>,
    Extension(req_repo): Extension<ServiceRequestRepository>,
) -> AccountResult<impl IntoResponse> {
    let req = req_repo
        .find_by_id(id)
        .await
        .map_err(|_| AccountError::InternalError("Error consultando solicitud.".to_string()))?
        .ok_or(AccountError::NotFound)?;

    if !can_view_request(&auth, &req, &user_repo, &colab_repo, &req_repo).await? {
        return Err(AccountError::Forbidden(
            "No tienes permiso para ver esta solicitud.".to_string(),
        ));
    }

    let offers = req_repo
        .list_offers(id)
        .await
        .map_err(|_| AccountError::InternalError("Error consultando ofertas.".to_string()))?;
    let evidence = req_repo
        .list_evidence(id)
        .await
        .map_err(|_| AccountError::InternalError("Error consultando evidencia.".to_string()))?;

    Ok(Json(ServiceRequestDetailResponse {
        request: req,
        offers,
        evidence,
    }))
}

/// POST /api/requests/{id}/offers — Un colaborador verificado envía o actualiza su oferta
pub async fn create_offer_handler(
    auth: AuthUser,
    Path(request_id): Path<Uuid>,
    Extension(colab_repo): Extension<CollaboratorRepository>,
    Extension(req_repo): Extension<ServiceRequestRepository>,
    Json(payload): Json<CreateOfferPayload>,
) -> AccountResult<impl IntoResponse> {
    let colab = colab_repo
        .find_by_user_id(auth.user_id)
        .await
        .map_err(|_| AccountError::InternalError("Error consultando colaborador.".to_string()))?
        .ok_or_else(|| {
            AccountError::Forbidden("Debes ser un colaborador verificado para ofertar.".to_string())
        })?;

    if colab.state != VerifyStatus::Verified {
        return Err(AccountError::Forbidden(
            "Tu cuenta de colaborador aún no está verificada.".to_string(),
        ));
    }

    let req = req_repo
        .find_by_id(request_id)
        .await
        .map_err(|_| AccountError::InternalError("Error consultando solicitud.".to_string()))?
        .ok_or(AccountError::NotFound)?;

    if req.client_id == auth.user_id {
        return Err(AccountError::BadRequest(
            "No puedes ofertar en tu propia solicitud.".to_string(),
        ));
    }

    if !req.status.is_open_for_offers() {
        return Err(AccountError::BadRequest(
            "Esta solicitud ya no acepta ofertas.".to_string(),
        ));
    }

    let proposed_price = validate_offer_price(payload.proposed_price)
        .map_err(AccountError::BadRequest)?;
    if let Some(eta) = payload.eta_minutes {
        if !(5..=10_080).contains(&eta) {
            return Err(AccountError::BadRequest(
                "El tiempo estimado de llegada debe estar entre 5 y 10080 minutos.".to_string(),
            ));
        }
    }

    let offer = ServiceOffer {
        id: Uuid::new_v4(),
        request_id,
        collaborator_id: colab.id,
        collaborator_name: None,
        proposed_price,
        message: payload
            .message
            .map(|m| m.trim().to_string())
            .filter(|m| !m.is_empty()),
        eta_minutes: payload.eta_minutes,
        status: OfferStatus::Pending,
        created_at: Utc::now(),
    };

    let saved = req_repo
        .create_offer(&offer)
        .await
        .map_err(|e| AccountError::InternalError(format!("Error guardando oferta: {}", e)))?;

    Ok((StatusCode::CREATED, Json(saved)))
}

/// POST /api/requests/{id}/offers/{offer_id}/accept — Cliente acepta una oferta y asigna la solicitud
pub async fn accept_offer_handler(
    auth: AuthUser,
    Path((request_id, offer_id)): Path<(Uuid, Uuid)>,
    Extension(req_repo): Extension<ServiceRequestRepository>,
) -> AccountResult<impl IntoResponse> {
    let req = req_repo
        .find_by_id(request_id)
        .await
        .map_err(|_| AccountError::InternalError("Error consultando solicitud.".to_string()))?
        .ok_or(AccountError::NotFound)?;

    if req.client_id != auth.user_id {
        return Err(AccountError::Forbidden(
            "Solo el cliente dueño de la solicitud puede aceptar ofertas.".to_string(),
        ));
    }

    if !req.status.is_open_for_offers() {
        return Err(AccountError::BadRequest(
            "La solicitud ya no está abierta para asignar ofertas.".to_string(),
        ));
    }

    let updated = req_repo
        .accept_offer_atomic(request_id, offer_id)
        .await
        .map_err(|e| AccountError::InternalError(format!("Error aceptando oferta: {}", e)))?
        .ok_or_else(|| AccountError::BadRequest("Oferta no encontrada o no disponible.".to_string()))?;

    Ok(Json(updated))
}

/// POST /api/requests/{id}/status — Colaborador asignado o Admin actualiza estado
pub async fn update_service_status_handler(
    auth: AuthUser,
    Path(request_id): Path<Uuid>,
    Extension(user_repo): Extension<UserRepository>,
    Extension(colab_repo): Extension<CollaboratorRepository>,
    Extension(req_repo): Extension<ServiceRequestRepository>,
    Json(payload): Json<UpdateServiceStatusPayload>,
) -> AccountResult<impl IntoResponse> {
    let req = req_repo
        .find_by_id(request_id)
        .await
        .map_err(|_| AccountError::InternalError("Error consultando solicitud.".to_string()))?
        .ok_or(AccountError::NotFound)?;

    let admin = is_admin(&user_repo, &auth).await?;
    let assigned_collab = match req.collaborator_id {
        Some(colab_id) => matches!(
            colab_repo.find_by_user_id(auth.user_id).await.map_err(|_| {
                AccountError::InternalError("Error consultando colaborador.".to_string())
            })?,
            Some(c) if c.id == colab_id
        ),
        None => false,
    };

    if !admin && !assigned_collab {
        return Err(AccountError::Forbidden(
            "Solo el colaborador asignado o administración pueden cambiar el estado.".to_string(),
        ));
    }

    if !req.status.can_transition_to(payload.status) {
        return Err(AccountError::BadRequest(format!(
            "Transición inválida de {} a {}.",
            req.status.as_str(),
            payload.status.as_str()
        )));
    }

    let reason = payload
        .reason
        .as_deref()
        .map(str::trim)
        .filter(|r| !r.is_empty());

    let updated = req_repo
        .update_status(request_id, payload.status, reason)
        .await
        .map_err(|_| AccountError::InternalError("Error actualizando estado.".to_string()))?
        .ok_or(AccountError::NotFound)?;

    Ok(Json(updated))
}

/// POST /api/requests/{id}/cancel — Cliente o Admin cancela una solicitud
pub async fn cancel_service_request_handler(
    auth: AuthUser,
    Path(request_id): Path<Uuid>,
    Extension(user_repo): Extension<UserRepository>,
    Extension(req_repo): Extension<ServiceRequestRepository>,
    Json(payload): Json<CancelServiceRequestPayload>,
) -> AccountResult<impl IntoResponse> {
    let req = req_repo
        .find_by_id(request_id)
        .await
        .map_err(|_| AccountError::InternalError("Error consultando solicitud.".to_string()))?
        .ok_or(AccountError::NotFound)?;

    let admin = is_admin(&user_repo, &auth).await?;
    if req.client_id != auth.user_id && !admin {
        return Err(AccountError::Forbidden(
            "Solo el cliente dueño o administración pueden cancelar esta solicitud.".to_string(),
        ));
    }

    if !req.status.can_transition_to(ServiceStatus::Cancelled) {
        return Err(AccountError::BadRequest(
            "Esta solicitud ya no puede cancelarse.".to_string(),
        ));
    }

    let reason = payload
        .reason
        .as_deref()
        .map(str::trim)
        .filter(|r| !r.is_empty())
        .unwrap_or("Cancelada por el usuario");

    let updated = req_repo
        .update_status(request_id, ServiceStatus::Cancelled, Some(reason))
        .await
        .map_err(|_| AccountError::InternalError("Error cancelando solicitud.".to_string()))?
        .ok_or(AccountError::NotFound)?;

    Ok(Json(updated))
}

/// POST /api/requests/{id}/evidence — Sube evidencia fotográfica (antes/durante/después)
pub async fn upload_evidence_handler(
    auth: AuthUser,
    Path(request_id): Path<Uuid>,
    Extension(user_repo): Extension<UserRepository>,
    Extension(colab_repo): Extension<CollaboratorRepository>,
    Extension(req_repo): Extension<ServiceRequestRepository>,
    mut multipart: Multipart,
) -> AccountResult<impl IntoResponse> {
    let req = req_repo
        .find_by_id(request_id)
        .await
        .map_err(|_| AccountError::InternalError("Error consultando solicitud.".to_string()))?
        .ok_or(AccountError::NotFound)?;

    if !can_participate_in_request(&auth, &req, &user_repo, &colab_repo).await? {
        return Err(AccountError::Forbidden(
            "No tienes permiso para subir evidencia en esta solicitud.".to_string(),
        ));
    }

    let mut stage: Option<EvidenceStage> = None;
    let mut caption: Option<String> = None;
    let mut file_bytes: Option<Vec<u8>> = None;

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| AccountError::DocumentError(format!("Error leyendo multipart: {}", e)))?
    {
        let name = field.name().unwrap_or_default().to_string();
        match name.as_str() {
            "stage" => {
                let text = field.text().await.map_err(|e| {
                    AccountError::DocumentError(format!("Error leyendo etapa: {}", e))
                })?;
                stage = EvidenceStage::parse_str(&text);
            }
            "caption" => {
                let text = field.text().await.map_err(|e| {
                    AccountError::DocumentError(format!("Error leyendo comentario: {}", e))
                })?;
                let trimmed = text.trim();
                if !trimmed.is_empty() {
                    caption = Some(trimmed.chars().take(300).collect());
                }
            }
            "file" => {
                let bytes = field.bytes().await.map_err(|e| {
                    AccountError::DocumentError(format!("Error leyendo imagen: {}", e))
                })?;
                if bytes.len() > MAX_EVIDENCE_SIZE_BYTES {
                    return Err(AccountError::DocumentError(
                        "La imagen excede el límite de 10 MB.".to_string(),
                    ));
                }
                file_bytes = Some(bytes.to_vec());
            }
            _ => {}
        }
    }

    let stage = stage.ok_or_else(|| {
        AccountError::BadRequest("Etapa de evidencia inválida (before, during, after).".to_string())
    })?;
    let bytes = file_bytes
        .ok_or_else(|| AccountError::BadRequest("Debes adjuntar una imagen en 'file'.".to_string()))?;

    let ext = detect_allowed_image_extension(&bytes).ok_or_else(|| {
        AccountError::DocumentError(
            "Formato no permitido. Usa JPG, PNG o WEBP válido.".to_string(),
        )
    })?;

    let dir = PathBuf::from(BASE_DOCS_PATH)
        .join("requests")
        .join(request_id.to_string());
    fs::create_dir_all(&dir)
        .await
        .map_err(|e| AccountError::InternalError(format!("Error creando carpeta: {}", e)))?;

    let evidence_id = Uuid::new_v4();
    let file_path = dir.join(format!("{}_{}.{}", stage.as_str(), evidence_id, ext));
    fs::write(&file_path, &bytes)
        .await
        .map_err(|e| AccountError::InternalError(format!("Error guardando imagen: {}", e)))?;

    let evidence = ServiceEvidence {
        id: evidence_id,
        request_id,
        uploaded_by: auth.user_id,
        stage,
        caption,
        created_at: Utc::now(),
    };

    req_repo
        .create_evidence(&evidence, &file_path.to_string_lossy())
        .await
        .map_err(|e| AccountError::InternalError(format!("Error registrando evidencia: {}", e)))?;

    Ok((StatusCode::CREATED, Json(evidence)))
}

/// GET /api/requests/{id}/evidence/{evidence_id}/file — Descarga autenticada de evidencia
pub async fn get_evidence_file_handler(
    auth: AuthUser,
    Path((request_id, evidence_id)): Path<(Uuid, Uuid)>,
    Extension(user_repo): Extension<UserRepository>,
    Extension(colab_repo): Extension<CollaboratorRepository>,
    Extension(req_repo): Extension<ServiceRequestRepository>,
) -> AccountResult<impl IntoResponse> {
    let req = req_repo
        .find_by_id(request_id)
        .await
        .map_err(|_| AccountError::InternalError("Error consultando solicitud.".to_string()))?
        .ok_or(AccountError::NotFound)?;

    if !can_view_request(&auth, &req, &user_repo, &colab_repo, &req_repo).await? {
        return Err(AccountError::Forbidden(
            "No tienes permiso para ver esta evidencia.".to_string(),
        ));
    }

    let (_, file_path) = req_repo
        .find_evidence_file(request_id, evidence_id)
        .await
        .map_err(|_| AccountError::InternalError("Error consultando archivo.".to_string()))?
        .ok_or(AccountError::NotFound)?;

    let bytes = fs::read(&file_path)
        .await
        .map_err(|_| AccountError::NotFound)?;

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

    Ok(([(header::CONTENT_TYPE, content_type)], bytes))
}
