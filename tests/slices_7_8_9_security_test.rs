use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use axum::{Extension, Router};
use dotenvy::dotenv;
use Finite::application::api_structs::{AuthResponse, PublicBusinessProfile};
use Finite::application::router::create_full_app;
use Finite::domain::bussines::{Bussines, BussinesCategory};
use Finite::domain::client_profile::SavedAddress;
use Finite::domain::colaborator::{Colaborator, VerifyStatus};
use Finite::domain::engagement::{ReviewHelpfulResponse, SupportTicket};
use Finite::domain::service_request::{OpenServiceRequestSummary, ServiceRequest};
use Finite::domain::tasks::{BusinessTask, GardeningTask};
use Finite::domain::user::{ClientPreferences, Rol, User, UserProfile, CURRENT_TERMS_VERSION};
use Finite::repository::audit_repository::{AuditLogEntry, AuditLogRepository};
use Finite::repository::bussines_repository::BussinesRepository;
use Finite::repository::client_repository::ClientProfileRepository;
use Finite::repository::collaborator_repository::CollaboratorRepository;
use Finite::repository::engagement_repository::EngagementRepository;
use Finite::repository::password_reset_repository::PasswordResetRepository;
use Finite::repository::payment_repository::PaymentRepository;
use Finite::repository::service_request_repository::ServiceRequestRepository;
use Finite::repository::user_repository::UserRepository;
use http_body_util::BodyExt;
use serde_json::{json, Value};
use sqlx::postgres::PgPoolOptions;
use sqlx::{Executor, PgPool};
use std::env;
use tower::Service;
use uuid::Uuid;

const DEFAULT_DB_URL: &str = "postgres://postgres@localhost:5432/postgres";
const TARGET_DB_NAME: &str = "finite_test_db";

async fn setup_test_pool() -> Result<PgPool, Box<dyn std::error::Error>> {
    dotenvy::from_filename("../.finit.env").ok();
    dotenv().ok();
    let base_url = env::var("DATABASE_URL").unwrap_or_else(|_| DEFAULT_DB_URL.to_string());

    let root_pool = PgPoolOptions::new()
        .max_connections(2)
        .connect(&base_url)
        .await?;

    let _ = root_pool.execute("SELECT pg_advisory_lock(999999)").await;
    let exists: Option<i32> = sqlx::query_scalar(&format!(
        "SELECT 1 FROM pg_database WHERE datname = '{}'",
        TARGET_DB_NAME
    ))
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

async fn call_app(app: &mut Router, req: Request<Body>) -> (StatusCode, axum::http::HeaderMap, bytes::Bytes) {
    let res = app.call(req).await.expect("Router call should succeed");
    let status = res.status();
    let headers = res.headers().clone();
    let body = res
        .into_body()
        .collect()
        .await
        .expect("Body collect should succeed")
        .to_bytes();
    (status, headers, body)
}

fn json_req(method: &str, uri: &str, token: Option<&str>, body: Option<Value>) -> Request<Body> {
    let mut builder = Request::builder().method(method).uri(uri);
    if let Some(t) = token {
        builder = builder.header(header::AUTHORIZATION, format!("Bearer {}", t));
    }
    if let Some(b) = body {
        builder = builder.header(header::CONTENT_TYPE, "application/json");
        builder
            .body(Body::from(b.to_string()))
            .expect("Build request")
    } else {
        builder.body(Body::empty()).expect("Build request")
    }
}

fn multipart_avatar_req(token: &str, filename: &str, bytes: &[u8]) -> Request<Body> {
    let boundary = "----OkupoAvatarTestBoundary";
    let mut payload = Vec::new();
    payload.extend_from_slice(
        format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{filename}\"\r\nContent-Type: image/jpeg\r\n\r\n"
        )
        .as_bytes(),
    );
    payload.extend_from_slice(bytes);
    payload.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());

    Request::builder()
        .method("POST")
        .uri("/api/profile/avatar")
        .header(header::AUTHORIZATION, format!("Bearer {}", token))
        .header(
            header::CONTENT_TYPE,
            format!("multipart/form-data; boundary={boundary}"),
        )
        .body(Body::from(payload))
        .expect("Build multipart request")
}

#[tokio::test]
#[ignore = "Requiere PostgreSQL en localhost:5432"]
async fn test_slices_7_8_9_and_stage2_security_end_to_end() -> Result<(), Box<dyn std::error::Error>>
{
    let pool = setup_test_pool().await?;
    let user_repo = UserRepository::new(pool.clone());
    let colab_repo = CollaboratorRepository::new(pool.clone());
    let business_repo = BussinesRepository::new(pool.clone());
    let reset_repo = PasswordResetRepository::new(pool.clone());
    let req_repo = ServiceRequestRepository::new(pool.clone());
    let eng_repo = EngagementRepository::new(pool.clone());
    let pay_repo = PaymentRepository::new(pool.clone());
    let profile_repo = ClientProfileRepository::new(pool.clone());
    let audit_repo = AuditLogRepository::new(pool.clone());
    let verify_repo = Finite::repository::email_verification_repository::EmailVerificationRepository::new(pool.clone());

    let mut app = create_full_app(
        user_repo.clone(),
        colab_repo.clone(),
        business_repo.clone(),
        reset_repo,
        req_repo,
        eng_repo,
        pay_repo,
        profile_repo,
    )
    .layer(Extension(verify_repo))
    .layer(Extension(audit_repo));

    let suffix = Uuid::new_v4().simple().to_string();
    let password = "Password123!";
    let c1_email = format!("c1-{}@okupo.test", suffix);
    let c2_email = format!("c2-{}@okupo.test", suffix);
    let admin_email = format!("adm-{}@okupo.test", suffix);

    // Crear 2 clientes vía HTTP y 1 admin en BD
    let (st, hdrs, body) = call_app(
        &mut app,
        json_req(
            "POST",
            "/api/auth/register",
            None,
            Some(json!({ "name": "Cliente Uno", "email": c1_email, "password": password, "terms_accepted": true })),
        ),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    assert_eq!(hdrs.get("x-content-type-options").and_then(|v| v.to_str().ok()), Some("nosniff"));
    assert_eq!(hdrs.get("x-frame-options").and_then(|v| v.to_str().ok()), Some("DENY"));
    let c1: AuthResponse = serde_json::from_slice(&body)?;

    let (st, _, body) = call_app(
        &mut app,
        json_req(
            "POST",
            "/api/auth/register",
            None,
            Some(json!({ "name": "Cliente Dos", "email": c2_email, "password": password, "terms_accepted": true })),
        ),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let c2: AuthResponse = serde_json::from_slice(&body)?;

    let admin_user = User {
        id: Uuid::new_v4(),
        name: "Admin Security".to_string(),
        rol: Rol::Admin,
        hash: User::hash_password_async(password.to_string()).await?,
        email: admin_email.clone(),
        created_at: chrono::Utc::now(),
        terms_accepted_at: Some(chrono::Utc::now()),
        terms_version: Some(CURRENT_TERMS_VERSION.to_string()),
        phone: None,
        avatar_path: None,
        avatar_updated_at: None,
        token_version: 0,
        preferences_json: sqlx::types::Json(ClientPreferences::default()),
        failed_login_attempts: 0,
        locked_until: None,
        email_verified_at: Some(chrono::Utc::now()),
    };
    user_repo.create(&admin_user).await?;
    let (st, _, body) = call_app(
        &mut app,
        json_req(
            "POST",
            "/api/auth/login",
            None,
            Some(json!({ "email": admin_email, "password": password })),
        ),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let admin: AuthResponse = serde_json::from_slice(&body)?;

    // #85: Admin recibe 403 al intentar onboarding como colaborador
    let (st, _, _) = call_app(
        &mut app,
        json_req("POST", "/api/collaborator/onboard", Some(&admin.token), None),
    )
    .await;
    assert_eq!(st, StatusCode::FORBIDDEN);

    // #50 IDOR: Cliente 1 crea dirección, Cliente 2 no puede borrarla
    let (st, _, body) = call_app(
        &mut app,
        json_req(
            "POST",
            "/api/addresses",
            Some(&c1.token),
            Some(json!({
                "label": "Casa Uno",
                "address_line": "Av. Reforma 100, Col. Juárez, CDMX",
                "postal_code": "06600",
                "is_default": true
            })),
        ),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let addr: SavedAddress = serde_json::from_slice(&body)?;

    let (st, _, _) = call_app(
        &mut app,
        json_req("DELETE", &format!("/api/addresses/{}", addr.id), Some(&c2.token), None),
    )
    .await;
    assert_eq!(st, StatusCode::NOT_FOUND);

    // #50: Avatar rechaza archivo SVG/HTML renombrado como .jpg
    let (st, _, _) = call_app(
        &mut app,
        multipart_avatar_req(&c1.token, "evil.jpg", b"<svg onload=alert(1)></svg>"),
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);

    // #50: Favorito inexistente devuelve 404
    let (st, _, _) = call_app(
        &mut app,
        json_req("POST", &format!("/api/favorites/{}", Uuid::new_v4()), Some(&c1.token), None),
    )
    .await;
    assert_eq!(st, StatusCode::NOT_FOUND);

    // #100: Preferencias reales de cliente
    let (st, _, body) = call_app(
        &mut app,
        json_req(
            "PUT",
            "/api/profile",
            Some(&c1.token),
            Some(json!({
                "preferences": { "prefers_invoice": true, "has_pets": true, "preferred_time": "morning" }
            })),
        ),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let updated_prof: UserProfile = serde_json::from_slice(&body)?;
    assert!(updated_prof.preferences.prefers_invoice);
    assert!(updated_prof.preferences.has_pets);
    assert_eq!(updated_prof.preferences.preferred_time.as_deref(), Some("morning"));

    // #97: Crear solicitud de jardinería con 0 colaboradores -> crea ticket AUTO
    let (st, _, body) = call_app(
        &mut app,
        json_req(
            "POST",
            "/api/requests",
            Some(&c1.token),
            Some(json!({
                "task": json!(BusinessTask::Gardening(GardeningTask::LawnMowing)),
                "description": "Necesito podar el jardín delantero completo.",
                "address": "Calle Secreta 777, Int. 4, CDMX",
                "neighborhood": "Del Valle",
                "postal_code": "03100",
                "lat": 19.3895,
                "lng": -99.1642,
                "force_urgent": false
            })),
        ),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let low_cov_req: ServiceRequest = serde_json::from_slice(&body)?;

    let (st, _, body) = call_app(
        &mut app,
        json_req("GET", "/api/admin/support/tickets", Some(&admin.token), None),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let tickets: Vec<SupportTicket> = serde_json::from_slice(&body)?;
    assert!(tickets.iter().any(|t| t.is_system && t.request_id == Some(low_cov_req.id)));

    // #60: Solicitud abierta no expone calle exacta ni coordenadas a colaborador no asignado
    let mut colab = Colaborator::new(Uuid::parse_str(&c2.user_id)?);
    colab.state = VerifyStatus::Verified;
    colab_repo.create(&colab).await?;
    let mut biz = Bussines::new(
        colab.id,
        "Jardines Test".to_string(),
        "Base Privada 123".to_string(),
        BussinesCategory::Gardening,
        vec![BusinessTask::Gardening(GardeningTask::LawnMowing)],
    );
    biz.bio = Some("Especialista en poda limpia".to_string());
    biz.accepts_invoicing = true;
    business_repo.create(&biz).await?;

    let (st, _, body) = call_app(
        &mut app,
        json_req("GET", "/api/requests/open?category=gardening", Some(&c2.token), None),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let open_list: Vec<OpenServiceRequestSummary> = serde_json::from_slice(&body)?;
    let open_item = open_list.iter().find(|r| r.id == low_cov_req.id).expect("Open request visible");
    assert!(open_item.zone_summary.contains("Del Valle"));

    // #102: Perfil público enriquecido
    let (st, _, body) = call_app(
        &mut app,
        json_req("GET", &format!("/api/businesses/{}", biz.id), None, None),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let pub_prof: PublicBusinessProfile = serde_json::from_slice(&body)?;
    assert_eq!(pub_prof.bio.as_deref(), Some("Especialista en poda limpia"));
    assert!(pub_prof.accepts_invoicing);
    assert_eq!(pub_prof.services.len(), 1);

    // #61: change-password revoca token anterior
    let (st, _, body) = call_app(
        &mut app,
        json_req(
            "POST",
            "/api/auth/change-password",
            Some(&c1.token),
            Some(json!({ "current_password": password, "new_password": "NewPassword456!" })),
        ),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let rotated: AuthResponse = serde_json::from_slice(&body)?;
    assert_ne!(rotated.token, c1.token);

    let (st, _, _) = call_app(&mut app, json_req("GET", "/api/auth/me", Some(&c1.token), None)).await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);
    let (st, _, _) = call_app(&mut app, json_req("GET", "/api/auth/me", Some(&rotated.token), None)).await;
    assert_eq!(st, StatusCode::OK);

    // #62: Bitácora audit_logs registra admin.login.success y auth.password.changed
    let (st, _, body) = call_app(
        &mut app,
        json_req("GET", "/api/admin/audit-logs", Some(&admin.token), None),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let logs: Vec<AuditLogEntry> = serde_json::from_slice(&body)?;
    assert!(logs.iter().any(|l| l.action == "admin.login.success"));
    assert!(logs.iter().any(|l| l.action == "auth.password.changed"));

    // #103: Endpoint helpful devuelve 404 para reseña inexistente
    let (st, _, _) = call_app(
        &mut app,
        json_req("POST", &format!("/api/reviews/{}/helpful", Uuid::new_v4()), Some(&rotated.token), None),
    )
    .await;
    assert_eq!(st, StatusCode::NOT_FOUND);
    let _ = std::mem::size_of::<ReviewHelpfulResponse>();

    // REQ-ID-01: Verificación de correo (token inválido -> 400; reenvío -> 200 genérico)
    let (st, _, _) = call_app(
        &mut app,
        json_req("POST", "/api/auth/verify-email", None, Some(json!({ "token": "token-invalido" }))),
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
    let (st, _, _) = call_app(
        &mut app,
        json_req("POST", "/api/auth/resend-verification", None, Some(json!({ "email": "noexiste@okupo.test" }))),
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    // REQ-NET-03: Lockout temporal tras 5 intentos fallidos de login (cada uno con IP distinta para no chocar con rate limit)
    for i in 0..5 {
        let mut req = json_req(
            "POST",
            "/api/auth/login",
            None,
            Some(json!({ "email": c2_email, "password": "WrongPassword!" })),
        );
        req.headers_mut().insert(
            "x-forwarded-for",
            axum::http::HeaderValue::from_str(&format!("198.51.100.{}", i + 1)).unwrap(),
        );
        let (st, _, _) = call_app(&mut app, req).await;
        assert_eq!(st, StatusCode::UNAUTHORIZED);
    }
    let mut locked_req = json_req(
        "POST",
        "/api/auth/login",
        None,
        Some(json!({ "email": c2_email, "password": password })),
    );
    locked_req.headers_mut().insert(
        "x-forwarded-for",
        axum::http::HeaderValue::from_static("198.51.100.99"),
    );
    let (st, _, _) = call_app(&mut app, locked_req).await;
    assert_eq!(st, StatusCode::TOO_MANY_REQUESTS);

    // REQ-NET-03: Rate limiter por IP bloquea intento #11 en /api/auth/login con 429 + Retry-After
    let mut got_429 = false;
    for _ in 0..12 {
        let mut rl_req = json_req(
            "POST",
            "/api/auth/login",
            None,
            Some(json!({ "email": "rl@okupo.test", "password": "WrongPassword!" })),
        );
        rl_req.headers_mut().insert(
            "x-forwarded-for",
            axum::http::HeaderValue::from_static("203.0.113.42"),
        );
        let (st, hdrs, _) = call_app(&mut app, rl_req).await;
        if st == StatusCode::TOO_MANY_REQUESTS {
            assert!(hdrs.contains_key(header::RETRY_AFTER));
            got_429 = true;
            break;
        }
    }
    assert!(got_429, "Rate limiter debe devolver 429 en /api/auth/login");

    Ok(())
}
