use crate::application::login::login_handler;
use crate::application::register::register_handler;
use crate::repository::user_repository::UserRepository;
use axum::Extension;
use axum::{Router, routing::post};

pub fn auth_routes(repo: UserRepository) -> Router {
    Router::new()
        .route("/login", post(login_handler))
        .route("/register", post(register_handler))
        .layer(Extension(repo))
}

pub fn login_routes(repo: UserRepository) -> Router {
    auth_routes(repo)
}
