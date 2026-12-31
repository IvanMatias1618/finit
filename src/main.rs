use axum::http::{header, HeaderValue, Method};
use dotenvy::dotenv;
use Finite::application::auth::{is_production, validate_jwt_config_on_startup};
use Finite::application::password_reset::validate_mailer_config_on_startup;
use Finite::application::payment::validate_payment_config_on_startup;
use Finite::application::router::create_full_app;
use Finite::domain::user::{Rol, User};
use Finite::repository::audit_repository::AuditLogRepository;
use Finite::repository::bussines_repository::BussinesRepository;
use Finite::repository::client_repository::ClientProfileRepository;
use Finite::repository::collaborator_repository::CollaboratorRepository;
use Finite::repository::email_verification_repository::EmailVerificationRepository;
use Finite::repository::engagement_repository::EngagementRepository;
use Finite::repository::password_reset_repository::PasswordResetRepository;
use Finite::repository::payment_repository::PaymentRepository;
use Finite::repository::service_request_repository::ServiceRequestRepository;
use Finite::repository::user_repository::UserRepository;
use sqlx::postgres::PgPoolOptions;
use std::env;
use tokio::net::TcpListener;
use tower_http::cors::CorsLayer;

fn build_cors_layer() -> CorsLayer {
    let default_origins = "http://localhost:5173,http://127.0.0.1:5173";
    let origins_raw = env::var("ALLOWED_ORIGINS").unwrap_or_else(|_| default_origins.to_string());
    let origins: Vec<HeaderValue> = origins_raw
        .split(',')
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .filter_map(|s| s.parse::<HeaderValue>().ok())
        .collect();

    CorsLayer::new()
        .allow_origin(origins)
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PUT,
            Method::DELETE,
            Method::OPTIONS,
        ])
        .allow_headers([header::CONTENT_TYPE, header::AUTHORIZATION, header::ACCEPT])
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Prefiere .finit.env en la carpeta raíz (fuera del repo Git); fallback a finit/.env
    dotenvy::from_filename("../.finit.env").ok();
    dotenv().ok();

    println!("Starting Finite backend server...");

    // Valida configuración crítica antes de aceptar tráfico
    validate_jwt_config_on_startup()?;
    validate_mailer_config_on_startup()?;
    validate_payment_config_on_startup()?;
    if is_production() {
        let origins = env::var("ALLOWED_ORIGINS").unwrap_or_default();
        if origins.trim().is_empty()
            || origins.contains('*')
            || origins.contains("localhost")
            || origins.contains("127.0.0.1")
        {
            return Err(
                "ALLOWED_ORIGINS en producción debe contener solo dominios HTTPS reales (sin '*', localhost ni 127.0.0.1)."
                    .into(),
            );
        }
        let public_url = env::var("PUBLIC_APP_URL").unwrap_or_default();
        if public_url.trim().is_empty()
            || !public_url.starts_with("https://")
            || public_url.contains("localhost")
            || public_url.contains("127.0.0.1")
        {
            return Err(
                "PUBLIC_APP_URL en producción debe ser una URL https:// real (sin localhost ni 127.0.0.1)."
                    .into(),
            );
        }
    }

    let database_url = env::var("DATABASE_URL")
        .unwrap_or_else(|_| "postgres://postgres@localhost:5432/postgres".to_string());

    println!("Connecting to database...");

    let pool = PgPoolOptions::new()
        .max_connections(5)
        .connect(&database_url)
        .await?;

    println!("Database connected successfully.");

    // Ejecutamos migraciones SQL versionadas
    sqlx::migrate!("./migrations").run(&pool).await?;
    println!("Database migrations applied.");

    let user_repo = UserRepository::new(pool.clone());
    let colab_repo = CollaboratorRepository::new(pool.clone());
    let business_repo = BussinesRepository::new(pool.clone());
    let reset_repo = PasswordResetRepository::new(pool.clone());
    let req_repo = ServiceRequestRepository::new(pool.clone());
    let eng_repo = EngagementRepository::new(pool.clone());
    let pay_repo = PaymentRepository::new(pool.clone());
    let profile_repo = ClientProfileRepository::new(pool.clone());
    let verify_repo = EmailVerificationRepository::new(pool.clone());
    let audit_repo = AuditLogRepository::new(pool);

    // Bootstrap del usuario Administrador por defecto (los admins adicionales solo se crean en okupoadmin)
    let admin_email =
        User::normalize_email(&env::var("ADMIN_EMAIL").unwrap_or_else(|_| "admin@okupo.com".to_string()));
    let admin_pass = match env::var("ADMIN_PASSWORD") {
        Ok(pass) if !pass.trim().is_empty() => pass,
        _ => {
            if is_production() {
                return Err(
                    "ADMIN_PASSWORD es obligatorio cuando APP_ENV=production.".into(),
                );
            }
            eprintln!(
                "⚠️  [WARN] ADMIN_PASSWORD no está definido; usando contraseña por defecto solo para desarrollo."
            );
            "admin123".to_string()
        }
    };

    if let Ok(None) = user_repo.find_by_email(&admin_email).await {
        let admin_user = User {
            id: uuid::Uuid::new_v4(),
            name: "Administrador Okupo".to_string(),
            rol: Rol::Admin,
            hash: User::hash_password_async(admin_pass).await?,
            email: admin_email.clone(),
            created_at: chrono::Utc::now(),
            terms_accepted_at: Some(chrono::Utc::now()),
            terms_version: Some(Finite::domain::user::CURRENT_TERMS_VERSION.to_string()),
            phone: None,
            avatar_path: None,
            avatar_updated_at: None,
            token_version: 0,
            preferences_json: sqlx::types::Json(Finite::domain::user::ClientPreferences::default()),
            failed_login_attempts: 0,
            locked_until: None,
            email_verified_at: Some(chrono::Utc::now()),
        };
        user_repo.create(&admin_user).await?;
        println!("👑 Usuario Administrador inicializado: {}", admin_email);
    }

    let cors = build_cors_layer();
    let app = create_full_app(
        user_repo,
        colab_repo,
        business_repo,
        reset_repo,
        req_repo,
        eng_repo,
        pay_repo,
        profile_repo,
    )
    .layer(axum::Extension(verify_repo))
    .layer(axum::Extension(audit_repo))
    .layer(cors);

    let default_bind = if is_production() {
        "127.0.0.1:3000"
    } else {
        "0.0.0.0:3000"
    };
    let addr = env::var("BIND_ADDR").unwrap_or_else(|_| default_bind.to_string());
    println!("Server running on http://{}", addr);

    let listener = TcpListener::bind(addr).await?;
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<std::net::SocketAddr>(),
    )
    .await?;

    Ok(())
}
