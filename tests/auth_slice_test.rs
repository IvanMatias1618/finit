use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use dotenvy::dotenv;
use Finite::application::api_structs::{AuthResponse, HealthResponse, MessageResponse};
use Finite::application::password_reset::PasswordResetMailer;
use Finite::application::router::create_app_with_mailer;
use Finite::domain::user::{Rol, UserProfile};
use Finite::repository::bussines_repository::BussinesRepository;
use Finite::repository::collaborator_repository::CollaboratorRepository;
use Finite::repository::password_reset_repository::PasswordResetRepository;
use Finite::repository::user_repository::UserRepository;
use http_body_util::BodyExt;
use serde_json::{json, Value};
use sqlx::postgres::PgPoolOptions;
use sqlx::{Executor, PgPool};
use std::env;
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use tower::Service;
use uuid::Uuid;

const DEFAULT_DB_URL: &str = "postgres://postgres@localhost:5432/postgres";
const TARGET_DB_NAME: &str = "finite_test_db";

#[derive(Default)]
struct CaptureMailer {
    sent_urls: Mutex<Vec<(String, String)>>,
}

impl CaptureMailer {
    fn last_token_for(&self, email: &str) -> Option<String> {
        let guard = self.sent_urls.lock().unwrap();
        guard
            .iter()
            .rev()
            .find(|(e, _)| e == email)
            .and_then(|(_, url)| url.split("token=").nth(1).map(|t| t.to_string()))
    }
}

impl PasswordResetMailer for CaptureMailer {
    fn send_reset_email<'a>(
        &'a self,
        to_email: &'a str,
        _to_name: &'a str,
        reset_url: &'a str,
        _ttl_minutes: i64,
    ) -> Pin<Box<dyn Future<Output = Result<(), String>> + Send + 'a>> {
        let email = to_email.to_string();
        let url = reset_url.to_string();
        Box::pin(async move {
            self.sent_urls.lock().unwrap().push((email, url));
            Ok(())
        })
    }
}

async fn setup_test_pool() -> Result<PgPool, Box<dyn std::error::Error>> {
    dotenv().ok();
    let base_url = env::var("DATABASE_URL").unwrap_or_else(|_| DEFAULT_DB_URL.to_string());

    let root_pool = PgPoolOptions::new()
        .max_connections(2)
        .connect(&base_url)
        .await?;

    let _ = root_pool.execute("SELECT pg_advisory_lock(999999)").await;
    let exists: Option<i32> = sqlx::query_scalar(
        &format!("SELECT 1 FROM pg_database WHERE datname = '{}'", TARGET_DB_NAME),
    )
    .fetch_optional(&root_pool)
    .await?;

    if exists.is_none() {
        let _ = root_pool
            .execute(format!("CREATE DATABASE {}", TARGET_DB_NAME).as_str())
            .await;
    }
    let _ = root_pool.execute("SELECT pg_advisory_unlock(999999)").await;
    root_pool.close().await;

    let target_url = if let Some((prefix, _)) = base_url.rsplit_once('/') {
        format!("{}/{}", prefix, TARGET_DB_NAME)
    } else {
        format!("postgres://postgres@localhost:5432/{}", TARGET_DB_NAME)
    };

    let pool = PgPoolOptions::new()
        .max_connections(5)
        .connect(&target_url)
        .await?;

    let _ = pool.execute("SELECT pg_advisory_lock(888888)").await;
    sqlx::migrate!("./migrations").run(&pool).await?;
    let _ = pool.execute("SELECT pg_advisory_unlock(888888)").await;

    Ok(pool)
}

async fn call_app(
    app: &mut axum::Router,
    req: Request<Body>,
) -> (StatusCode, bytes::Bytes) {
    let res = app.call(req).await.expect("Router call should succeed");
    let status = res.status();
    let body = res
        .into_body()
        .collect()
        .await
        .expect("Body collect should succeed")
        .to_bytes();
    (status, body)
}

fn json_post(uri: &str, body: Value) -> Request<Body> {
    Request::builder()
        .method("POST")
        .uri(uri)
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(body.to_string()))
        .unwrap()
}

#[tokio::test]
#[ignore = "Requiere PostgreSQL en localhost:5432"]
async fn test_auth_vertical_slice_end_to_end() -> Result<(), Box<dyn std::error::Error>> {
    let pool = setup_test_pool().await?;
    let user_repo = UserRepository::new(pool.clone());
    let colab_repo = CollaboratorRepository::new(pool.clone());
    let business_repo = BussinesRepository::new(pool.clone());
    let reset_repo = PasswordResetRepository::new(pool.clone());
    let mailer = Arc::new(CaptureMailer::default());

    let mut app = create_app_with_mailer(
        user_repo.clone(),
        colab_repo,
        business_repo,
        reset_repo,
        mailer.clone(),
    );

    // 1. Health endpoint
    let (status, body) = call_app(
        &mut app,
        Request::builder().uri("/api/health").body(Body::empty())?,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let health: HealthResponse = serde_json::from_slice(&body)?;
    assert_eq!(health.status, "ok");
    assert_eq!(health.database, "ok");

    let unique = Uuid::new_v4();
    let raw_email = format!("  Slice_{}@Example.COM ", unique);
    let normalized_email = format!("slice_{}@example.com", unique);

    // 2. Registro sin aceptar términos -> 400
    let (status, _) = call_app(
        &mut app,
        json_post(
            "/api/auth/register",
            json!({
                "name": "Usuario Slice",
                "email": raw_email,
                "password": "Password123!",
                "terms_accepted": false
            }),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    // 3. Contraseña débil -> 400
    let (status, _) = call_app(
        &mut app,
        json_post(
            "/api/auth/register",
            json!({
                "name": "Usuario Slice",
                "email": raw_email,
                "password": "short",
                "terms_accepted": true
            }),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    // 4. Registro exitoso -> 201, rol siempre Client, email normalizado, terms guardados
    let (status, body) = call_app(
        &mut app,
        json_post(
            "/api/auth/register",
            json!({
                "name": "  Usuario Slice ",
                "email": raw_email,
                "password": "Password123!",
                "terms_accepted": true
            }),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let reg: AuthResponse = serde_json::from_slice(&body)?;
    assert_eq!(reg.rol, Rol::Client);
    assert_eq!(reg.user.email, normalized_email);
    assert_eq!(reg.user.name, "Usuario Slice");
    assert!(reg.user.terms_accepted_at.is_some());

    // 5. Duplicado case-insensitive -> 409
    let (status, _) = call_app(
        &mut app,
        json_post(
            "/api/auth/register",
            json!({
                "name": "Otro",
                "email": normalized_email.to_uppercase(),
                "password": "Password123!",
                "terms_accepted": true
            }),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);

    // 6. Login fallido (password mala vs email inexistente) -> mismo mensaje genérico 401
    let (status_bad_pw, body_bad_pw) = call_app(
        &mut app,
        json_post(
            "/api/auth/login",
            json!({ "email": normalized_email, "password": "WrongPassword!" }),
        ),
    )
    .await;
    let (status_no_user, body_no_user) = call_app(
        &mut app,
        json_post(
            "/api/auth/login",
            json!({ "email": format!("no_{}@example.com", unique), "password": "WrongPassword!" }),
        ),
    )
    .await;
    assert_eq!(status_bad_pw, StatusCode::UNAUTHORIZED);
    assert_eq!(status_no_user, StatusCode::UNAUTHORIZED);
    assert_eq!(body_bad_pw, body_no_user);

    // 7. GET /api/auth/me sin token -> 401; con token válido -> 200 con perfil real
    let (status, _) = call_app(
        &mut app,
        Request::builder().uri("/api/auth/me").body(Body::empty())?,
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    let (status, body) = call_app(
        &mut app,
        Request::builder()
            .uri("/api/auth/me")
            .header(header::AUTHORIZATION, format!("Bearer {}", reg.token))
            .body(Body::empty())?,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let me: UserProfile = serde_json::from_slice(&body)?;
    assert_eq!(me.email, normalized_email);
    assert_eq!(me.rol, Rol::Client);

    // 8. Forgot password -> siempre 200, captura token de un solo uso
    let (status, body) = call_app(
        &mut app,
        json_post(
            "/api/auth/forgot-password",
            json!({ "email": normalized_email.to_uppercase() }),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let _: MessageResponse = serde_json::from_slice(&body)?;
    let token = mailer
        .last_token_for(&normalized_email)
        .expect("Debe enviar enlace de recuperación");

    // 9. Reset password -> 200
    let (status, _) = call_app(
        &mut app,
        json_post(
            "/api/auth/reset-password",
            json!({ "token": token, "new_password": "NewPassword456!" }),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    // 10. Reusar token -> 400
    let (status, _) = call_app(
        &mut app,
        json_post(
            "/api/auth/reset-password",
            json!({ "token": token, "new_password": "AnotherPassword789!" }),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    // 11. Login con contraseña vieja falla; con contraseña nueva funciona
    let (status, _) = call_app(
        &mut app,
        json_post(
            "/api/auth/login",
            json!({ "email": normalized_email, "password": "Password123!" }),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    let (status, _) = call_app(
        &mut app,
        json_post(
            "/api/auth/login",
            json!({ "email": normalized_email, "password": "NewPassword456!" }),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    // Limpieza
    let user_id = Uuid::parse_str(&reg.user_id)?;
    user_repo.delete_by_id(user_id).await?;

    Ok(())
}
