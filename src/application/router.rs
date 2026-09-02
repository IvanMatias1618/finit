use crate::application::collaborator::{
    approve_collaborator_handler, get_collaborator_detail_handler,
    get_collaborator_document_file_handler, get_collaborator_status_handler,
    list_pending_collaborators_handler, onboard_collaborator_handler, register_business_handler,
    reject_collaborator_handler, update_facilities_handler, upload_document_handler,
    verify_collaborator_handler,
};
use crate::application::login::login_handler;
use crate::application::register::register_handler;
use crate::repository::bussines_repository::BussinesRepository;
use crate::repository::collaborator_repository::CollaboratorRepository;
use crate::repository::user_repository::UserRepository;
use axum::routing::{get, post, put};
use axum::Extension;
use axum::Router;

pub fn auth_routes(repo: UserRepository) -> Router {
    Router::new()
        .route("/login", post(login_handler))
        .route("/register", post(register_handler))
        .layer(Extension(repo))
}

pub fn login_routes(repo: UserRepository) -> Router {
    auth_routes(repo)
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
            post(upload_document_handler),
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
}

pub fn create_app(
    user_repo: UserRepository,
    colab_repo: CollaboratorRepository,
    business_repo: BussinesRepository,
) -> Router {
    Router::new()
        .merge(auth_routes(user_repo.clone()))
        .merge(collaborator_routes())
        .merge(admin_routes())
        .layer(Extension(user_repo))
        .layer(Extension(colab_repo))
        .layer(Extension(business_repo))
}
