use crate::application::auth::AuthUser;
use crate::domain::errors::{AccountError, AccountResult};
use crate::domain::payment::{
    validate_invoice_payload, CreateInvoiceRequestPayload, CreatePaymentIntentResponse,
    InvoiceRecord, InvoiceStatus, PaymentRecord, PaymentStatus,
};
use crate::domain::pricing::OkupoSplit;
use crate::domain::user::Rol;
use crate::repository::collaborator_repository::CollaboratorRepository;
use crate::repository::payment_repository::PaymentRepository;
use crate::repository::service_request_repository::ServiceRequestRepository;
use crate::repository::user_repository::UserRepository;
use axum::extract::Path;
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::{Extension, Json};
use chrono::Utc;
use std::env;
use uuid::Uuid;

pub fn has_live_conekta_key() -> bool {
    env::var("CONEKTA_PRIVATE_KEY")
        .map(|v| !v.trim().is_empty())
        .unwrap_or(false)
}

/// Bloquea el arranque si se configura una llave real de Conekta antes de implementar
/// órdenes reales y webhook firmado con idempotencia (ver P0.2).
pub fn validate_payment_config_on_startup() -> Result<(), Box<dyn std::error::Error>> {
    if has_live_conekta_key() {
        return Err(
            "CONEKTA_PRIVATE_KEY está configurada, pero el flujo real de Conekta y su webhook firmado aún no están implementados. Retira la llave para operar en sandbox explícito."
                .into(),
        );
    }
    Ok(())
}

/// POST /api/requests/{id}/payments/intent — Crea intención de pago con split oficial OkupoSplit
/// Mientras no existan llaves reales de Conekta (ver tareasHumanas/pagos-conekta/solicitud.md),
/// opera en modo sandbox explícito (`provider = "mock_sandbox"`).
pub async fn create_payment_intent_handler(
    auth: AuthUser,
    Path(request_id): Path<Uuid>,
    Extension(req_repo): Extension<ServiceRequestRepository>,
    Extension(pay_repo): Extension<PaymentRepository>,
) -> AccountResult<impl IntoResponse> {
    let req = req_repo
        .find_by_id(request_id)
        .await
        .map_err(|_| AccountError::InternalError("Error consultando solicitud.".to_string()))?
        .ok_or(AccountError::NotFound)?;

    if req.client_id != auth.user_id {
        return Err(AccountError::Forbidden(
            "Solo el cliente dueño puede iniciar el pago de esta solicitud.".to_string(),
        ));
    }

    if has_live_conekta_key() {
        return Err(AccountError::BadRequest(
            "Pagos reales con Conekta aún no habilitados: falta integración de órdenes y webhook firmado. Retira CONEKTA_PRIVATE_KEY para usar sandbox."
                .to_string(),
        ));
    }

    let sandbox_mode = true;
    let payment_id = Uuid::new_v4();
    let now = Utc::now();
    let split = OkupoSplit::calculate(req.quoted_price);

    let payment = PaymentRecord {
        id: payment_id,
        request_id,
        client_id: auth.user_id,
        amount: req.quoted_price,
        currency: "MXN".to_string(),
        provider: "mock_sandbox".to_string(),
        provider_ref: Some(format!("sbx_ord_{}", payment_id.simple())),
        status: PaymentStatus::Pending,
        split,
        created_at: now,
        updated_at: now,
    };

    pay_repo
        .create_payment(&payment)
        .await
        .map_err(|_| AccountError::InternalError("Error creando intención de pago.".to_string()))?;

    let notice =
        "Modo sandbox activo: no se realizó cargo real. La pasarela Conekta se activará cuando estén listos los cargos y el webhook firmado."
            .to_string();

    Ok((
        StatusCode::CREATED,
        Json(CreatePaymentIntentResponse {
            payment,
            sandbox_mode,
            notice,
        }),
    ))
}

/// GET /api/requests/{id}/payments — Pagos asociados a una solicitud
pub async fn list_request_payments_handler(
    auth: AuthUser,
    Path(request_id): Path<Uuid>,
    Extension(user_repo): Extension<UserRepository>,
    Extension(colab_repo): Extension<CollaboratorRepository>,
    Extension(req_repo): Extension<ServiceRequestRepository>,
    Extension(pay_repo): Extension<PaymentRepository>,
) -> AccountResult<impl IntoResponse> {
    let req = req_repo
        .find_by_id(request_id)
        .await
        .map_err(|_| AccountError::InternalError("Error consultando solicitud.".to_string()))?
        .ok_or(AccountError::NotFound)?;

    let mut allowed = req.client_id == auth.user_id;
    if !allowed && auth.rol == Rol::Admin {
        if let Ok(Some(u)) = user_repo.find_by_id(auth.user_id).await {
            allowed = u.rol == Rol::Admin;
        }
    }
    if !allowed {
        if let Some(colab_id) = req.collaborator_id {
            if let Ok(Some(c)) = colab_repo.find_by_user_id(auth.user_id).await {
                allowed = c.id == colab_id;
            }
        }
    }

    if !allowed {
        return Err(AccountError::Forbidden(
            "No tienes permiso para ver los pagos de esta solicitud.".to_string(),
        ));
    }

    let payments = pay_repo
        .list_payments_for_request(request_id)
        .await
        .map_err(|_| AccountError::InternalError("Error consultando pagos.".to_string()))?;

    Ok(Json(payments))
}

/// POST /api/payments/webhook/conekta — Endpoint reservado para webhooks de Conekta
pub async fn conekta_webhook_handler() -> impl IntoResponse {
    (
        StatusCode::NOT_IMPLEMENTED,
        Json(serde_json::json!({
            "error": "Webhook Conekta pendiente de configuración (ver tareasHumanas/pagos-conekta/solicitud.md)."
        })),
    )
}

/// POST /api/invoices/request — Registra una solicitud de factura CFDI 4.0
pub async fn request_invoice_handler(
    auth: AuthUser,
    Extension(pay_repo): Extension<PaymentRepository>,
    Json(payload): Json<CreateInvoiceRequestPayload>,
) -> AccountResult<impl IntoResponse> {
    let payment = pay_repo
        .find_payment_by_id(payload.payment_id)
        .await
        .map_err(|_| AccountError::InternalError("Error consultando pago.".to_string()))?
        .ok_or(AccountError::NotFound)?;

    if payment.client_id != auth.user_id {
        return Err(AccountError::Forbidden(
            "No tienes permiso para facturar este pago.".to_string(),
        ));
    }

    if pay_repo
        .find_invoice_by_payment(payload.payment_id)
        .await
        .map_err(|_| AccountError::InternalError("Error verificando factura.".to_string()))?
        .is_some()
    {
        return Err(AccountError::InvalidAccount(
            "Ya existe una solicitud de factura para este pago.".to_string(),
        ));
    }

    let (rfc, razon_social, regimen_fiscal, uso_cfdi, codigo_postal, email) =
        validate_invoice_payload(&payload).map_err(AccountError::BadRequest)?;

    let invoice = InvoiceRecord {
        id: Uuid::new_v4(),
        payment_id: payload.payment_id,
        user_id: auth.user_id,
        rfc,
        razon_social,
        regimen_fiscal,
        uso_cfdi,
        codigo_postal,
        email,
        status: InvoiceStatus::Requested,
        pdf_url: None,
        xml_url: None,
        created_at: Utc::now(),
    };

    pay_repo
        .create_invoice(&invoice)
        .await
        .map_err(|_| AccountError::InternalError("Error registrando solicitud de factura.".to_string()))?;

    Ok((StatusCode::CREATED, Json(invoice)))
}

/// GET /api/invoices/mine — Lista las solicitudes de factura del usuario autenticado
pub async fn list_my_invoices_handler(
    auth: AuthUser,
    Extension(pay_repo): Extension<PaymentRepository>,
) -> AccountResult<impl IntoResponse> {
    let invoices = pay_repo
        .list_invoices_by_user(auth.user_id)
        .await
        .map_err(|_| AccountError::InternalError("Error consultando facturas.".to_string()))?;
    Ok(Json(invoices))
}
