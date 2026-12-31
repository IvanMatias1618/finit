use crate::application::auth::AuthUser;
use crate::domain::documentation::BASE_DOCS_PATH;
use crate::domain::engagement::{
    validate_message_body, validate_rating, validate_support_ticket, ClientReview,
    CollaboratorReviewsResponse, CreateReviewPayload, CreateSupportTicketPayload, PortfolioItem,
    ReplySupportTicketPayload, RequestMessage, ReviewHelpfulResponse, SendMessagePayload,
    ServiceReview, SupportTicket, SupportTicketStatus,
};
use crate::domain::errors::{AccountError, AccountResult};
use crate::domain::service_request::{
    detect_allowed_image_extension, ServiceStatus, MAX_EVIDENCE_SIZE_BYTES,
};
use crate::domain::user::Rol;
use crate::repository::audit_repository::AuditLogRepository;
use crate::repository::collaborator_repository::CollaboratorRepository;
use crate::repository::engagement_repository::EngagementRepository;
use crate::repository::service_request_repository::ServiceRequestRepository;
use crate::repository::user_repository::UserRepository;
use axum::extract::{Multipart, Path};
use axum::http::{header, StatusCode};
use axum::response::IntoResponse;
use axum::{Extension, Json};
use chrono::Utc;
use std::path::PathBuf;
use tokio::fs;
use uuid::Uuid;

async fn ensure_admin(user_repo: &UserRepository, auth: &AuthUser) -> AccountResult<()> {
    if auth.rol != Rol::Admin {
        return Err(AccountError::Forbidden("Requiere rol Admin.".to_string()));
    }
    let user = user_repo
        .find_by_id(auth.user_id)
        .await
        .map_err(|_| AccountError::InternalError("Error verificando permisos.".to_string()))?;
    if !matches!(user, Some(u) if u.rol == Rol::Admin) {
        return Err(AccountError::Forbidden("Requiere rol Admin.".to_string()));
    }
    Ok(())
}

async fn ensure_chat_participant(
    auth: &AuthUser,
    request_id: Uuid,
    user_repo: &UserRepository,
    colab_repo: &CollaboratorRepository,
    req_repo: &ServiceRequestRepository,
) -> AccountResult<()> {
    let req = req_repo
        .find_by_id(request_id)
        .await
        .map_err(|_| AccountError::InternalError("Error consultando solicitud.".to_string()))?
        .ok_or(AccountError::NotFound)?;

    if req.client_id == auth.user_id {
        return Ok(());
    }
    if ensure_admin(user_repo, auth).await.is_ok() {
        return Ok(());
    }
    if let Some(colab) = colab_repo
        .find_by_user_id(auth.user_id)
        .await
        .map_err(|_| AccountError::InternalError("Error consultando colaborador.".to_string()))?
    {
        if req.collaborator_id == Some(colab.id)
            || req_repo
                .has_offer_from_collaborator(request_id, colab.id)
                .await
                .unwrap_or(false)
        {
            return Ok(());
        }
    }

    Err(AccountError::Forbidden(
        "No eres participante de esta solicitud.".to_string(),
    ))
}

/// GET /api/requests/{id}/messages
pub async fn list_messages_handler(
    auth: AuthUser,
    Path(request_id): Path<Uuid>,
    Extension(user_repo): Extension<UserRepository>,
    Extension(colab_repo): Extension<CollaboratorRepository>,
    Extension(req_repo): Extension<ServiceRequestRepository>,
    Extension(eng_repo): Extension<EngagementRepository>,
) -> AccountResult<impl IntoResponse> {
    ensure_chat_participant(&auth, request_id, &user_repo, &colab_repo, &req_repo).await?;
    let messages = eng_repo
        .list_messages(request_id)
        .await
        .map_err(|_| AccountError::InternalError("Error cargando mensajes.".to_string()))?;
    Ok(Json(messages))
}

/// POST /api/requests/{id}/messages
pub async fn send_message_handler(
    auth: AuthUser,
    Path(request_id): Path<Uuid>,
    Extension(user_repo): Extension<UserRepository>,
    Extension(colab_repo): Extension<CollaboratorRepository>,
    Extension(req_repo): Extension<ServiceRequestRepository>,
    Extension(eng_repo): Extension<EngagementRepository>,
    Json(payload): Json<SendMessagePayload>,
) -> AccountResult<impl IntoResponse> {
    ensure_chat_participant(&auth, request_id, &user_repo, &colab_repo, &req_repo).await?;
    let body = validate_message_body(&payload.body).map_err(AccountError::BadRequest)?;
    let sender_name = user_repo
        .find_by_id(auth.user_id)
        .await
        .ok()
        .flatten()
        .map(|u| u.name);

    let msg = RequestMessage {
        id: Uuid::new_v4(),
        request_id,
        sender_id: auth.user_id,
        sender_name,
        body,
        created_at: Utc::now(),
    };

    eng_repo
        .create_message(&msg)
        .await
        .map_err(|_| AccountError::InternalError("Error enviando mensaje.".to_string()))?;

    Ok((StatusCode::CREATED, Json(msg)))
}

/// POST /api/requests/{id}/review — Cliente califica una solicitud completada
pub async fn create_review_handler(
    auth: AuthUser,
    Path(request_id): Path<Uuid>,
    Extension(req_repo): Extension<ServiceRequestRepository>,
    Extension(eng_repo): Extension<EngagementRepository>,
    Json(payload): Json<CreateReviewPayload>,
) -> AccountResult<impl IntoResponse> {
    let req = req_repo
        .find_by_id(request_id)
        .await
        .map_err(|_| AccountError::InternalError("Error consultando solicitud.".to_string()))?
        .ok_or(AccountError::NotFound)?;

    if req.client_id != auth.user_id {
        return Err(AccountError::Forbidden(
            "Solo el cliente puede calificar esta solicitud.".to_string(),
        ));
    }
    if req.status != ServiceStatus::Completed {
        return Err(AccountError::BadRequest(
            "Solo puedes calificar una solicitud finalizada.".to_string(),
        ));
    }
    let collaborator_id = req.collaborator_id.ok_or_else(|| {
        AccountError::BadRequest("La solicitud no tiene colaborador asignado.".to_string())
    })?;

    if eng_repo
        .find_review_by_request(request_id)
        .await
        .map_err(|_| AccountError::InternalError("Error verificando reseña.".to_string()))?
        .is_some()
    {
        return Err(AccountError::InvalidAccount(
            "Esta solicitud ya fue calificada.".to_string(),
        ));
    }

    let rating = validate_rating(payload.rating).map_err(AccountError::BadRequest)?;
    let review = ServiceReview {
        id: Uuid::new_v4(),
        request_id,
        client_id: auth.user_id,
        client_name: None,
        collaborator_id,
        rating,
        comment: payload
            .comment
            .map(|c| c.trim().chars().take(1000).collect::<String>())
            .filter(|c| !c.is_empty()),
        task_label: Some(req.task_label),
        helpful_count: 0,
        created_at: Utc::now(),
    };

    eng_repo
        .create_review(&review)
        .await
        .map_err(|_| AccountError::InternalError("Error guardando calificación.".to_string()))?;

    Ok((StatusCode::CREATED, Json(review)))
}

/// GET /api/collaborators/{id}/reviews — Reseñas públicas de un colaborador
pub async fn list_collaborator_reviews_handler(
    Path(collaborator_id): Path<Uuid>,
    Extension(eng_repo): Extension<EngagementRepository>,
) -> AccountResult<impl IntoResponse> {
    let reviews = eng_repo
        .list_reviews_for_collaborator(collaborator_id)
        .await
        .map_err(|_| AccountError::InternalError("Error consultando reseñas.".to_string()))?;

    let total_reviews = reviews.len();
    let average_rating = if total_reviews == 0 {
        0.0
    } else {
        let sum: i32 = reviews.iter().map(|r| r.rating as i32).sum();
        ((sum as f64 / total_reviews as f64) * 100.0).round() / 100.0
    };

    Ok(Json(CollaboratorReviewsResponse {
        collaborator_id,
        average_rating,
        total_reviews,
        reviews,
    }))
}

/// POST /api/collaborator/portfolio — Colaborador sube foto a su portafolio
pub async fn upload_portfolio_item_handler(
    auth: AuthUser,
    Extension(colab_repo): Extension<CollaboratorRepository>,
    Extension(eng_repo): Extension<EngagementRepository>,
    mut multipart: Multipart,
) -> AccountResult<impl IntoResponse> {
    let colab = colab_repo
        .find_by_user_id(auth.user_id)
        .await
        .map_err(|_| AccountError::InternalError("Error consultando colaborador.".to_string()))?
        .ok_or_else(|| AccountError::Forbidden("No tienes perfil de colaborador.".to_string()))?;

    let mut title = String::new();
    let mut description: Option<String> = None;
    let mut category = "general".to_string();
    let mut file_bytes: Option<Vec<u8>> = None;

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| AccountError::DocumentError(format!("Error leyendo multipart: {}", e)))?
    {
        match field.name().unwrap_or_default() {
            "title" => {
                title = field.text().await.unwrap_or_default().trim().to_string();
            }
            "description" => {
                let txt = field.text().await.unwrap_or_default();
                let trimmed = txt.trim();
                if !trimmed.is_empty() {
                    description = Some(trimmed.chars().take(500).collect());
                }
            }
            "category" => {
                let txt = field.text().await.unwrap_or_default();
                if !txt.trim().is_empty() {
                    category = txt.trim().to_string();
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

    if title.len() < 3 {
        return Err(AccountError::BadRequest(
            "El título debe tener al menos 3 caracteres.".to_string(),
        ));
    }
    let bytes = file_bytes
        .ok_or_else(|| AccountError::BadRequest("Debes adjuntar una imagen en 'file'.".to_string()))?;
    let ext = detect_allowed_image_extension(&bytes).ok_or_else(|| {
        AccountError::DocumentError("Formato no permitido. Usa JPG, PNG o WEBP.".to_string())
    })?;

    let dir = PathBuf::from(BASE_DOCS_PATH)
        .join("portfolio")
        .join(colab.id.to_string());
    fs::create_dir_all(&dir)
        .await
        .map_err(|e| AccountError::InternalError(format!("Error creando carpeta: {}", e)))?;

    let item_id = Uuid::new_v4();
    let file_path = dir.join(format!("{}.{}", item_id, ext));
    fs::write(&file_path, &bytes)
        .await
        .map_err(|e| AccountError::InternalError(format!("Error guardando imagen: {}", e)))?;

    let item = PortfolioItem {
        id: item_id,
        collaborator_id: colab.id,
        title: title.chars().take(180).collect(),
        description,
        category,
        created_at: Utc::now(),
    };

    eng_repo
        .create_portfolio_item(&item, &file_path.to_string_lossy())
        .await
        .map_err(|_| AccountError::InternalError("Error guardando portafolio.".to_string()))?;

    Ok((StatusCode::CREATED, Json(item)))
}

/// GET /api/collaborators/{id}/portfolio — Portafolio público
pub async fn list_portfolio_handler(
    Path(collaborator_id): Path<Uuid>,
    Extension(eng_repo): Extension<EngagementRepository>,
) -> AccountResult<impl IntoResponse> {
    let items = eng_repo
        .list_portfolio(collaborator_id)
        .await
        .map_err(|_| AccountError::InternalError("Error consultando portafolio.".to_string()))?;
    Ok(Json(items))
}

/// GET /api/portfolio/{item_id}/file — Imagen pública de portafolio
pub async fn get_portfolio_file_handler(
    Path(item_id): Path<Uuid>,
    Extension(eng_repo): Extension<EngagementRepository>,
) -> AccountResult<impl IntoResponse> {
    let (_, file_path) = eng_repo
        .find_portfolio_file(item_id)
        .await
        .map_err(|_| AccountError::InternalError("Error consultando archivo.".to_string()))?
        .ok_or(AccountError::NotFound)?;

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
    Ok(([(header::CONTENT_TYPE, content_type)], bytes))
}

/// POST /api/support/tickets
pub async fn create_support_ticket_handler(
    auth: AuthUser,
    Extension(eng_repo): Extension<EngagementRepository>,
    Json(payload): Json<CreateSupportTicketPayload>,
) -> AccountResult<impl IntoResponse> {
    let (subject, message) =
        validate_support_ticket(&payload.subject, &payload.message).map_err(AccountError::BadRequest)?;
    let now = Utc::now();
    let ticket = SupportTicket {
        id: Uuid::new_v4(),
        user_id: auth.user_id,
        user_name: None,
        request_id: payload.request_id,
        subject,
        message,
        status: SupportTicketStatus::Open,
        admin_reply: None,
        is_system: false,
        created_at: now,
        updated_at: now,
    };

    eng_repo
        .create_ticket(&ticket)
        .await
        .map_err(|_| AccountError::InternalError("Error creando ticket de soporte.".to_string()))?;

    Ok((StatusCode::CREATED, Json(ticket)))
}

/// GET /api/support/tickets/mine
pub async fn list_my_tickets_handler(
    auth: AuthUser,
    Extension(eng_repo): Extension<EngagementRepository>,
) -> AccountResult<impl IntoResponse> {
    let tickets = eng_repo
        .list_tickets_by_user(auth.user_id)
        .await
        .map_err(|_| AccountError::InternalError("Error consultando tickets.".to_string()))?;
    Ok(Json(tickets))
}

/// GET /api/admin/support/tickets
pub async fn list_admin_tickets_handler(
    auth: AuthUser,
    Extension(user_repo): Extension<UserRepository>,
    Extension(eng_repo): Extension<EngagementRepository>,
) -> AccountResult<impl IntoResponse> {
    ensure_admin(&user_repo, &auth).await?;
    let tickets = eng_repo
        .list_all_tickets()
        .await
        .map_err(|_| AccountError::InternalError("Error consultando tickets.".to_string()))?;
    Ok(Json(tickets))
}

/// POST /api/admin/support/tickets/{id}/reply
pub async fn reply_support_ticket_handler(
    auth: AuthUser,
    Path(ticket_id): Path<Uuid>,
    Extension(user_repo): Extension<UserRepository>,
    Extension(eng_repo): Extension<EngagementRepository>,
    audit_opt: Option<Extension<AuditLogRepository>>,
    Json(payload): Json<ReplySupportTicketPayload>,
) -> AccountResult<impl IntoResponse> {
    ensure_admin(&user_repo, &auth).await?;
    let reply = validate_message_body(&payload.reply).map_err(AccountError::BadRequest)?;
    let updated = eng_repo
        .reply_ticket(ticket_id, &reply, payload.status)
        .await
        .map_err(|_| AccountError::InternalError("Error respondiendo ticket.".to_string()))?
        .ok_or(AccountError::NotFound)?;

    if let Some(Extension(audit)) = audit_opt {
        let target_id = ticket_id.to_string();
        let _ = audit
            .record(
                Some(auth.user_id),
                Some("Admin"),
                "admin.support.replied",
                Some("support_ticket"),
                Some(&target_id),
                None,
                serde_json::json!({ "status": payload.status.as_str() }),
            )
            .await;
    }

    Ok(Json(updated))
}

/// POST /api/reviews/{id}/helpful — Alterna voto "útil" de un usuario autenticado en una reseña
pub async fn toggle_review_helpful_handler(
    auth: AuthUser,
    Path(review_id): Path<Uuid>,
    Extension(eng_repo): Extension<EngagementRepository>,
) -> AccountResult<impl IntoResponse> {
    let (helpful, helpful_count) = eng_repo
        .toggle_review_helpful(review_id, auth.user_id)
        .await
        .map_err(|_| AccountError::InternalError("Error registrando voto útil.".to_string()))?
        .ok_or(AccountError::NotFound)?;

    Ok(Json(ReviewHelpfulResponse {
        review_id,
        helpful,
        helpful_count,
    }))
}

/// POST /api/requests/{id}/client-review — Colaborador asignado califica trato del cliente
pub async fn create_client_review_handler(
    auth: AuthUser,
    Path(request_id): Path<Uuid>,
    Extension(colab_repo): Extension<CollaboratorRepository>,
    Extension(req_repo): Extension<ServiceRequestRepository>,
    Extension(eng_repo): Extension<EngagementRepository>,
    Json(payload): Json<CreateReviewPayload>,
) -> AccountResult<impl IntoResponse> {
    let req = req_repo
        .find_by_id(request_id)
        .await
        .map_err(|_| AccountError::InternalError("Error consultando solicitud.".to_string()))?
        .ok_or(AccountError::NotFound)?;

    let colab = colab_repo
        .find_by_user_id(auth.user_id)
        .await
        .map_err(|_| AccountError::InternalError("Error consultando colaborador.".to_string()))?
        .ok_or_else(|| AccountError::Forbidden("Solo colaboradores pueden calificar clientes.".to_string()))?;

    if req.collaborator_id != Some(colab.id) {
        return Err(AccountError::Forbidden(
            "Solo el colaborador asignado puede calificar al cliente.".to_string(),
        ));
    }
    if req.status != ServiceStatus::Completed {
        return Err(AccountError::BadRequest(
            "Solo puedes calificar una solicitud finalizada.".to_string(),
        ));
    }
    if eng_repo
        .find_client_review_by_request(request_id)
        .await
        .map_err(|_| AccountError::InternalError("Error verificando reseña.".to_string()))?
    {
        return Err(AccountError::InvalidAccount(
            "Ya calificaste al cliente en esta solicitud.".to_string(),
        ));
    }

    let rating = validate_rating(payload.rating).map_err(AccountError::BadRequest)?;
    let review = ClientReview {
        id: Uuid::new_v4(),
        request_id,
        collaborator_id: colab.id,
        client_id: req.client_id,
        rating,
        comment: payload
            .comment
            .map(|c| c.trim().chars().take(1000).collect::<String>())
            .filter(|c| !c.is_empty()),
        created_at: Utc::now(),
    };

    eng_repo
        .create_client_review(&review)
        .await
        .map_err(|_| AccountError::InternalError("Error guardando calificación del cliente.".to_string()))?;

    Ok((StatusCode::CREATED, Json(review)))
}

/// GET /api/notifications — Centro de notificaciones derivado de eventos reales
pub async fn list_notifications_handler(
    auth: AuthUser,
    Extension(user_repo): Extension<UserRepository>,
    Extension(colab_repo): Extension<CollaboratorRepository>,
    Extension(eng_repo): Extension<EngagementRepository>,
) -> AccountResult<impl IntoResponse> {
    let is_admin = ensure_admin(&user_repo, &auth).await.is_ok();
    let colab_id = colab_repo
        .find_by_user_id(auth.user_id)
        .await
        .ok()
        .flatten()
        .map(|c| c.id);
    let items = eng_repo
        .list_notifications_for_user(auth.user_id, is_admin, colab_id)
        .await
        .map_err(|_| AccountError::InternalError("Error cargando notificaciones.".to_string()))?;
    Ok(Json(items))
}
