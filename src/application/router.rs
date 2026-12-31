use crate::application::api_structs::HealthResponse;
use crate::application::catalog::{
    get_catalog_handler, get_categories_handler, list_available_businesses_handler,
    quote_service_handler,
};
use crate::application::client_profile::{
    add_favorite_handler, create_address_handler, delete_address_handler, delete_avatar_handler,
    get_user_avatar_handler, list_addresses_handler, list_favorites_handler,
    remove_favorite_handler, update_address_handler, update_profile_handler, upload_avatar_handler,
};
use crate::application::collaborator::{
    approve_collaborator_handler, get_collaborator_detail_handler,
    get_collaborator_document_file_handler, get_collaborator_status_handler,
    get_public_business_profile_handler, list_audit_logs_handler, list_my_businesses_handler,
    list_pending_collaborators_handler, onboard_collaborator_handler, register_business_handler,
    reject_collaborator_handler, update_facilities_handler, upload_document_handler,
    verify_collaborator_handler,
};
use crate::application::engagement::{
    create_client_review_handler, create_review_handler, create_support_ticket_handler,
    get_portfolio_file_handler, list_admin_tickets_handler, list_collaborator_reviews_handler,
    list_messages_handler, list_my_tickets_handler, list_notifications_handler,
    list_portfolio_handler, reply_support_ticket_handler, send_message_handler,
    toggle_review_helpful_handler, upload_portfolio_item_handler,
};
use crate::application::login::{login_handler, me_handler};
use crate::application::password_reset::{
    change_password_handler, forgot_password_handler, resend_verification_handler,
    reset_password_handler, verify_email_handler, DevLogMailer, PasswordResetMailer,
};
use crate::application::payment::{
    conekta_webhook_handler, create_payment_intent_handler, list_my_invoices_handler,
    list_request_payments_handler, request_invoice_handler,
};
use crate::application::rate_limit::{rate_limit_middleware, RateLimiter};
use crate::application::register::register_handler;
use crate::application::service_request::{
    accept_offer_handler, cancel_service_request_handler, create_offer_handler,
    create_service_request_handler, get_evidence_file_handler, get_service_request_detail_handler,
    list_collaborator_requests_handler, list_my_requests_handler, list_open_requests_handler,
    update_service_status_handler, upload_evidence_handler,
};
use crate::repository::bussines_repository::BussinesRepository;
use crate::repository::client_repository::ClientProfileRepository;
use crate::repository::collaborator_repository::CollaboratorRepository;
use crate::repository::engagement_repository::EngagementRepository;
use crate::repository::password_reset_repository::PasswordResetRepository;
use crate::repository::payment_repository::PaymentRepository;
use crate::repository::service_request_repository::ServiceRequestRepository;
use crate::repository::user_repository::UserRepository;
use axum::extract::{DefaultBodyLimit, Request};
use axum::http::{header, HeaderValue, StatusCode};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post, put};
use axum::{Extension, Json, Router};
use std::sync::Arc;

async fn security_headers_middleware(req: Request, next: Next) -> Response {
    let mut res = next.run(req).await;
    let headers = res.headers_mut();
    headers
        .entry(header::X_CONTENT_TYPE_OPTIONS)
        .or_insert(HeaderValue::from_static("nosniff"));
    headers
        .entry(header::X_FRAME_OPTIONS)
        .or_insert(HeaderValue::from_static("DENY"));
    headers
        .entry(header::REFERRER_POLICY)
        .or_insert(HeaderValue::from_static("strict-origin-when-cross-origin"));
    headers
        .entry("permissions-policy")
        .or_insert(HeaderValue::from_static("camera=(), microphone=(), geolocation=(self)"));
    res
}

async fn health_handler(Extension(user_repo): Extension<UserRepository>) -> impl IntoResponse {
    match user_repo.ping().await {
        Ok(()) => (
            StatusCode::OK,
            Json(HealthResponse {
                status: "ok".to_string(),
                database: "ok".to_string(),
            }),
        ),
        Err(_) => (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(HealthResponse {
                status: "degraded".to_string(),
                database: "error".to_string(),
            }),
        ),
    }
}

pub fn auth_routes() -> Router {
    Router::new()
        .route("/auth/login", post(login_handler))
        .route("/auth/register", post(register_handler))
        .route("/auth/me", get(me_handler))
        .route("/auth/forgot-password", post(forgot_password_handler))
        .route("/auth/reset-password", post(reset_password_handler))
        .route("/auth/change-password", post(change_password_handler))
        .route("/auth/verify-email", post(verify_email_handler))
        .route(
            "/auth/resend-verification",
            post(resend_verification_handler),
        )
}

pub fn catalog_routes() -> Router {
    Router::new()
        .route("/catalog", get(get_catalog_handler))
        .route("/catalog/categories", get(get_categories_handler))
        .route("/catalog/collaborators", get(list_available_businesses_handler))
        .route("/pricing/quote", post(quote_service_handler))
}

pub fn collaborator_routes() -> Router {
    Router::new()
        .route("/collaborator/onboard", post(onboard_collaborator_handler))
        .route("/collaborator/status", get(get_collaborator_status_handler))
        .route("/collaborator/business", post(register_business_handler))
        .route(
            "/collaborator/business/facilities",
            put(update_facilities_handler),
        )
        .route(
            "/collaborator/documents",
            post(upload_document_handler).layer(DefaultBodyLimit::max(12 * 1024 * 1024)),
        )
}

pub fn admin_routes() -> Router {
    Router::new()
        .route(
            "/admin/collaborators/pending",
            get(list_pending_collaborators_handler),
        )
        .route(
            "/admin/collaborators/{id}",
            get(get_collaborator_detail_handler),
        )
        .route(
            "/admin/collaborators/{id}/documents/{doc_type}",
            get(get_collaborator_document_file_handler),
        )
        .route(
            "/admin/collaborators/{id}/verify",
            post(verify_collaborator_handler),
        )
        .route(
            "/admin/collaborators/{id}/approve",
            post(approve_collaborator_handler),
        )
        .route(
            "/admin/collaborators/{id}/reject",
            post(reject_collaborator_handler),
        )
        .route("/admin/audit-logs", get(list_audit_logs_handler))
}

pub fn service_request_routes() -> Router {
    Router::new()
        .route("/requests", post(create_service_request_handler))
        .route("/requests/mine", get(list_my_requests_handler))
        .route("/requests/open", get(list_open_requests_handler))
        .route("/requests/{id}", get(get_service_request_detail_handler))
        .route("/requests/{id}/offers", post(create_offer_handler))
        .route(
            "/requests/{id}/offers/{offer_id}/accept",
            post(accept_offer_handler),
        )
        .route("/requests/{id}/status", post(update_service_status_handler))
        .route("/requests/{id}/cancel", post(cancel_service_request_handler))
        .route(
            "/requests/{id}/evidence",
            post(upload_evidence_handler).layer(DefaultBodyLimit::max(12 * 1024 * 1024)),
        )
        .route(
            "/requests/{id}/evidence/{evidence_id}/file",
            get(get_evidence_file_handler),
        )
        .route(
            "/collaborator/requests",
            get(list_collaborator_requests_handler),
        )
}

pub fn engagement_routes() -> Router {
    Router::new()
        .route(
            "/requests/{id}/messages",
            get(list_messages_handler).post(send_message_handler),
        )
        .route("/requests/{id}/review", post(create_review_handler))
        .route(
            "/requests/{id}/client-review",
            post(create_client_review_handler),
        )
        .route("/reviews/{id}/helpful", post(toggle_review_helpful_handler))
        .route("/notifications", get(list_notifications_handler))
        .route(
            "/collaborators/{id}/reviews",
            get(list_collaborator_reviews_handler),
        )
        .route(
            "/collaborator/portfolio",
            post(upload_portfolio_item_handler).layer(DefaultBodyLimit::max(12 * 1024 * 1024)),
        )
        .route(
            "/collaborators/{id}/portfolio",
            get(list_portfolio_handler),
        )
        .route(
            "/portfolio/{item_id}/file",
            get(get_portfolio_file_handler),
        )
        .route("/support/tickets", post(create_support_ticket_handler))
        .route("/support/tickets/mine", get(list_my_tickets_handler))
        .route("/admin/support/tickets", get(list_admin_tickets_handler))
        .route(
            "/admin/support/tickets/{id}/reply",
            post(reply_support_ticket_handler),
        )
        .route("/collaborator/businesses", get(list_my_businesses_handler))
        .route("/businesses/{id}", get(get_public_business_profile_handler))
}

pub fn payment_routes() -> Router {
    Router::new()
        .route(
            "/requests/{id}/payments/intent",
            post(create_payment_intent_handler),
        )
        .route("/requests/{id}/payments", get(list_request_payments_handler))
        .route("/payments/webhook/conekta", post(conekta_webhook_handler))
        .route("/invoices/request", post(request_invoice_handler))
        .route("/invoices/mine", get(list_my_invoices_handler))
}

pub fn client_profile_routes() -> Router {
    Router::new()
        .route("/profile", put(update_profile_handler))
        .route(
            "/profile/avatar",
            post(upload_avatar_handler)
                .delete(delete_avatar_handler)
                .layer(DefaultBodyLimit::max(6 * 1024 * 1024)),
        )
        .route("/users/{id}/avatar", get(get_user_avatar_handler))
        .route(
            "/addresses",
            get(list_addresses_handler).post(create_address_handler),
        )
        .route(
            "/addresses/{id}",
            put(update_address_handler).delete(delete_address_handler),
        )
        .route("/favorites", get(list_favorites_handler))
        .route(
            "/favorites/{collaborator_id}",
            post(add_favorite_handler).delete(remove_favorite_handler),
        )
}

pub fn create_app(
    user_repo: UserRepository,
    colab_repo: CollaboratorRepository,
    business_repo: BussinesRepository,
    reset_repo: PasswordResetRepository,
) -> Router {
    let mailer: Arc<dyn PasswordResetMailer> = Arc::new(DevLogMailer);
    create_app_with_mailer(user_repo, colab_repo, business_repo, reset_repo, mailer)
}

pub fn create_app_with_mailer(
    user_repo: UserRepository,
    colab_repo: CollaboratorRepository,
    business_repo: BussinesRepository,
    reset_repo: PasswordResetRepository,
    mailer: Arc<dyn PasswordResetMailer>,
) -> Router {
    let api_router = Router::new()
        .route("/health", get(health_handler))
        .merge(auth_routes())
        .merge(catalog_routes())
        .merge(collaborator_routes())
        .merge(admin_routes());

    Router::new()
        .nest("/api", api_router)
        .layer(Extension(user_repo))
        .layer(Extension(colab_repo))
        .layer(Extension(business_repo))
        .layer(Extension(reset_repo))
        .layer(Extension(mailer))
}

pub fn create_full_app(
    user_repo: UserRepository,
    colab_repo: CollaboratorRepository,
    business_repo: BussinesRepository,
    reset_repo: PasswordResetRepository,
    req_repo: ServiceRequestRepository,
    eng_repo: EngagementRepository,
    pay_repo: PaymentRepository,
    profile_repo: ClientProfileRepository,
) -> Router {
    let mailer: Arc<dyn PasswordResetMailer> = Arc::new(DevLogMailer);
    let api_router = Router::new()
        .route("/health", get(health_handler))
        .merge(auth_routes())
        .merge(catalog_routes())
        .merge(collaborator_routes())
        .merge(admin_routes())
        .merge(service_request_routes())
        .merge(engagement_routes())
        .merge(payment_routes())
        .merge(client_profile_routes());

    Router::new()
        .nest("/api", api_router)
        .layer(Extension(user_repo))
        .layer(Extension(colab_repo))
        .layer(Extension(business_repo))
        .layer(Extension(reset_repo))
        .layer(Extension(req_repo))
        .layer(Extension(eng_repo))
        .layer(Extension(pay_repo))
        .layer(Extension(profile_repo))
        .layer(Extension(mailer))
        .layer(middleware::from_fn_with_state(
            RateLimiter::new(),
            rate_limit_middleware,
        ))
        .layer(middleware::from_fn(security_headers_middleware))
}
