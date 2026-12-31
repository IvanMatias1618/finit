use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use axum::Router;
use dotenvy::dotenv;
use Finite::application::api_structs::AuthResponse;
use Finite::application::router::{create_full_app, engagement_routes, payment_routes, service_request_routes};
use Finite::domain::colaborator::{Colaborator, VerifyStatus};
use Finite::domain::engagement::{
    CollaboratorReviewsResponse, PortfolioItem, RequestMessage, ServiceReview, SupportTicket,
};
use Finite::domain::payment::{CreatePaymentIntentResponse, InvoiceRecord};
use Finite::domain::service_request::{
    ServiceEvidence, ServiceOffer, ServiceRequest, ServiceRequestDetailResponse, ServiceStatus,
};
use Finite::domain::tasks::{BusinessTask, PlumbingTask};
use Finite::domain::user::{Rol, User, CURRENT_TERMS_VERSION};
use Finite::repository::bussines_repository::BussinesRepository;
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

async fn call_app(app: &mut Router, req: Request<Body>) -> (StatusCode, bytes::Bytes) {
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

fn json_req(method: &str, uri: &str, token: Option<&str>, body: Option<Value>) -> Request<Body> {
    let mut builder = Request::builder().method(method).uri(uri);
    if let Some(t) = token {
        builder = builder.header(header::AUTHORIZATION, format!("Bearer {}", t));
    }
    if let Some(b) = body {
        builder = builder.header(header::CONTENT_TYPE, "application/json");
        builder.body(Body::from(b.to_string())).unwrap()
    } else {
        builder.body(Body::empty()).unwrap()
    }
}

fn multipart_image_req(
    uri: &str,
    token: &str,
    fields: &[(&str, &str)],
    filename: &str,
    content_type: &str,
    file_bytes: &[u8],
) -> Request<Body> {
    let boundary = "----OkupoTestBoundary7MA4YWxkTrZu0gW";
    let mut body = Vec::new();
    for (k, v) in fields {
        body.extend_from_slice(
            format!(
                "--{boundary}\r\nContent-Disposition: form-data; name=\"{k}\"\r\n\r\n{v}\r\n"
            )
            .as_bytes(),
        );
    }
    body.extend_from_slice(
        format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{filename}\"\r\nContent-Type: {content_type}\r\n\r\n"
        )
        .as_bytes(),
    );
    body.extend_from_slice(file_bytes);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());

    Request::builder()
        .method("POST")
        .uri(uri)
        .header(header::AUTHORIZATION, format!("Bearer {}", token))
        .header(
            header::CONTENT_TYPE,
            format!("multipart/form-data; boundary={boundary}"),
        )
        .body(Body::from(body))
        .unwrap()
}

/// Prueba ejecutable SIN PostgreSQL: verifica que todas las rutas privadas de
/// Slices 4, 5 y 6 rechacen peticiones sin token Bearer JWT (401 Unauthorized).
#[tokio::test]
async fn test_slices_4_5_6_routes_require_auth() -> Result<(), Box<dyn std::error::Error>> {
    let mut app = Router::new().nest(
        "/api",
        service_request_routes()
            .merge(engagement_routes())
            .merge(payment_routes()),
    );

    let dummy_id = Uuid::new_v4();
    let protected_cases = vec![
        ("POST", "/api/requests".to_string()),
        ("GET", "/api/requests/mine".to_string()),
        ("GET", "/api/requests/open".to_string()),
        ("GET", format!("/api/requests/{}", dummy_id)),
        ("POST", format!("/api/requests/{}/offers", dummy_id)),
        ("POST", format!("/api/requests/{}/status", dummy_id)),
        ("POST", format!("/api/requests/{}/cancel", dummy_id)),
        ("GET", "/api/collaborator/requests".to_string()),
        ("GET", format!("/api/requests/{}/messages", dummy_id)),
        ("POST", format!("/api/requests/{}/messages", dummy_id)),
        ("POST", format!("/api/requests/{}/review", dummy_id)),
        ("POST", "/api/support/tickets".to_string()),
        ("GET", "/api/support/tickets/mine".to_string()),
        ("GET", "/api/admin/support/tickets".to_string()),
        ("POST", format!("/api/requests/{}/payments/intent", dummy_id)),
        ("GET", format!("/api/requests/{}/payments", dummy_id)),
        ("POST", "/api/invoices/request".to_string()),
        ("GET", "/api/invoices/mine".to_string()),
    ];

    for (method, uri) in protected_cases {
        let (status, _) = call_app(&mut app, json_req(method, &uri, None, None)).await;
        assert_eq!(
            status,
            StatusCode::UNAUTHORIZED,
            "Se esperaba 401 sin JWT en {} {}",
            method,
            uri
        );
    }

    Ok(())
}

/// Flujo completo end-to-end contra PostgreSQL (`finite_test_db`).
/// Ejecutar con:
///   cargo test --test slices_4_5_6_test -- --ignored
#[tokio::test]
#[ignore]
async fn test_full_slices_4_5_6_workflow() -> Result<(), Box<dyn std::error::Error>> {
    let pool = setup_test_pool().await?;
    let user_repo = UserRepository::new(pool.clone());
    let colab_repo = CollaboratorRepository::new(pool.clone());
    let business_repo = BussinesRepository::new(pool.clone());
    let reset_repo = PasswordResetRepository::new(pool.clone());
    let req_repo = ServiceRequestRepository::new(pool.clone());
    let eng_repo = EngagementRepository::new(pool.clone());
    let pay_repo = PaymentRepository::new(pool.clone());
    let profile_repo = Finite::repository::client_repository::ClientProfileRepository::new(pool.clone());

    let mut app = create_full_app(
        user_repo.clone(),
        colab_repo.clone(),
        business_repo,
        reset_repo,
        req_repo,
        eng_repo,
        pay_repo,
        profile_repo,
    );

    let suffix = Uuid::new_v4().simple().to_string();
    let client_email = format!("cliente-{}@okupo.test", suffix);
    let colab_email = format!("tecnico-{}@okupo.test", suffix);
    let admin_email = format!("admin-{}@okupo.test", suffix);
    let password = "Password123!";

    // 1. Registrar Cliente y Colaborador vía HTTP
    let (st, body) = call_app(
        &mut app,
        json_req(
            "POST",
            "/api/auth/register",
            None,
            Some(json!({
                "name": "Ana Cliente",
                "email": client_email,
                "password": password,
                "terms_accepted": true
            })),
        ),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let client_auth: AuthResponse = serde_json::from_slice(&body)?;

    let (st, body) = call_app(
        &mut app,
        json_req(
            "POST",
            "/api/auth/register",
            None,
            Some(json!({
                "name": "Carlos Técnico",
                "email": colab_email,
                "password": password,
                "terms_accepted": true
            })),
        ),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let colab_auth: AuthResponse = serde_json::from_slice(&body)?;
    let colab_user_id = Uuid::parse_str(&colab_auth.user_id)?;

    // Crear Admin directo en BD y obtener JWT vía login
    let admin_user = User {
        id: Uuid::new_v4(),
        name: "Admin Test".to_string(),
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
        preferences_json: sqlx::types::Json(Finite::domain::user::ClientPreferences::default()),
        failed_login_attempts: 0,
        locked_until: None,
        email_verified_at: Some(chrono::Utc::now()),
    };
    user_repo.create(&admin_user).await?;

    let (st, body) = call_app(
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
    let admin_auth: AuthResponse = serde_json::from_slice(&body)?;

    // Crear colaborador verificado en BD para probar ofertas
    let colab = Colaborator {
        id: Uuid::new_v4(),
        user_id: colab_user_id,
        registrated_at: chrono::Utc::now(),
        state: VerifyStatus::Verified,
        rejection_reason: None,
        reviewed_at: Some(chrono::Utc::now()),
        reviewed_by: Some(admin_user.id),
    };
    colab_repo.create(&colab).await?;
    user_repo.update_rol(colab_user_id, Rol::Collaborator).await?;

    // 2. Slice 4: Cliente crea solicitud cotizada en servidor
    let task = BusinessTask::Plumbing(PlumbingTask::LeakRepair);
    let (st, body) = call_app(
        &mut app,
        json_req(
            "POST",
            "/api/requests",
            Some(&client_auth.token),
            Some(json!({
                "task": task,
                "description": "Tengo una fuga debajo de la tarja de la cocina.",
                "address": "Av. Reforma 250, Juárez, CDMX",
                "coordinates": "19.4270,-99.1677",
                "force_urgent": false
            })),
        ),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let created_req: ServiceRequest = serde_json::from_slice(&body)?;
    assert_eq!(created_req.status, ServiceStatus::Pending);
    assert!(created_req.quoted_price > 0.0);

    // 3. Colaborador lista abiertas y envía oferta
    let (st, body) = call_app(
        &mut app,
        json_req("GET", "/api/requests/open?category=plumbing", Some(&colab_auth.token), None),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let open_list: Vec<ServiceRequest> = serde_json::from_slice(&body)?;
    assert!(open_list.iter().any(|r| r.id == created_req.id));

    let (st, body) = call_app(
        &mut app,
        json_req(
            "POST",
            &format!("/api/requests/{}/offers", created_req.id),
            Some(&colab_auth.token),
            Some(json!({
                "proposed_price": created_req.quoted_price,
                "eta_minutes": 35,
                "message": "Llevo empaques y herramienta completa."
            })),
        ),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let offer: ServiceOffer = serde_json::from_slice(&body)?;

    // 4. Cliente acepta la oferta de forma atómica
    let (st, body) = call_app(
        &mut app,
        json_req(
            "POST",
            &format!("/api/requests/{}/offers/{}/accept", created_req.id, offer.id),
            Some(&client_auth.token),
            None,
        ),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let assigned: ServiceRequest = serde_json::from_slice(&body)?;
    assert_eq!(assigned.status, ServiceStatus::Assigned);
    assert_eq!(assigned.collaborator_id, Some(colab.id));

    // 5. Colaborador avanza estados válidos y valida rechazo de transición inválida
    let (st, _) = call_app(
        &mut app,
        json_req(
            "POST",
            &format!("/api/requests/{}/status", created_req.id),
            Some(&colab_auth.token),
            Some(json!({ "status": "completed" })),
        ),
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);

    for next in ["en_route", "in_progress", "completed"] {
        let (st, _) = call_app(
            &mut app,
            json_req(
                "POST",
                &format!("/api/requests/{}/status", created_req.id),
                Some(&colab_auth.token),
                Some(json!({ "status": next })),
            ),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "Falló transición a {}", next);
    }

    // 6. Evidencia fotográfica (PNG válido aceptado, PDF rechazado)
    let fake_png = [0x89u8, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 1];
    let (st, _) = call_app(
        &mut app,
        multipart_image_req(
            &format!("/api/requests/{}/evidence", created_req.id),
            &colab_auth.token,
            &[("stage", "after")],
            "doc.pdf",
            "application/pdf",
            b"%PDF-1.7 invalid",
        ),
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);

    let (st, body) = call_app(
        &mut app,
        multipart_image_req(
            &format!("/api/requests/{}/evidence", created_req.id),
            &colab_auth.token,
            &[("stage", "after"), ("caption", "Fuga reparada")],
            "after.png",
            "image/png",
            &fake_png,
        ),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let evidence: ServiceEvidence = serde_json::from_slice(&body)?;

    let (st, img_body) = call_app(
        &mut app,
        json_req(
            "GET",
            &format!("/api/requests/{}/evidence/{}/file", created_req.id, evidence.id),
            Some(&client_auth.token),
            None,
        ),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(img_body.as_ref(), &fake_png);

    // 7. Slice 5: Chat bidireccional, calificación y portafolio
    let (st, body) = call_app(
        &mut app,
        json_req(
            "POST",
            &format!("/api/requests/{}/messages", created_req.id),
            Some(&client_auth.token),
            Some(json!({ "body": "Gracias, quedó perfecto." })),
        ),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let _msg: RequestMessage = serde_json::from_slice(&body)?;

    let (st, body) = call_app(
        &mut app,
        json_req(
            "POST",
            &format!("/api/requests/{}/review", created_req.id),
            Some(&client_auth.token),
            Some(json!({ "rating": 5, "comment": "Excelente servicio y puntualidad." })),
        ),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let _rev: ServiceReview = serde_json::from_slice(&body)?;

    let (st, body) = call_app(
        &mut app,
        json_req("GET", &format!("/api/collaborators/{}/reviews", colab.id), None, None),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let reviews_summary: CollaboratorReviewsResponse = serde_json::from_slice(&body)?;
    assert_eq!(reviews_summary.total_reviews, 1);
    assert_eq!(reviews_summary.average_rating, 5.0);

    let (st, body) = call_app(
        &mut app,
        multipart_image_req(
            "/api/collaborator/portfolio",
            &colab_auth.token,
            &[("title", "Reparación cocina"), ("category", "plumbing")],
            "work.png",
            "image/png",
            &fake_png,
        ),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let _port: PortfolioItem = serde_json::from_slice(&body)?;

    // 8. Soporte (usuario crea, admin responde)
    let (st, body) = call_app(
        &mut app,
        json_req(
            "POST",
            "/api/support/tickets",
            Some(&client_auth.token),
            Some(json!({
                "request_id": created_req.id,
                "subject": "Consulta sobre factura",
                "message": "Quisiera confirmar los tiempos de emisión de CFDI."
            })),
        ),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let ticket: SupportTicket = serde_json::from_slice(&body)?;

    let (st, body) = call_app(
        &mut app,
        json_req(
            "POST",
            &format!("/api/admin/support/tickets/{}/reply", ticket.id),
            Some(&admin_auth.token),
            Some(json!({ "reply": "Se emite dentro de las próximas 24 horas.", "status": "resolved" })),
        ),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let replied: SupportTicket = serde_json::from_slice(&body)?;
    assert_eq!(replied.admin_reply.as_deref(), Some("Se emite dentro de las próximas 24 horas."));

    // 9. Slice 6: Intención de pago sandbox + solicitud de factura CFDI
    let (st, body) = call_app(
        &mut app,
        json_req(
            "POST",
            &format!("/api/requests/{}/payments/intent", created_req.id),
            Some(&client_auth.token),
            None,
        ),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let intent: CreatePaymentIntentResponse = serde_json::from_slice(&body)?;
    assert!(intent.sandbox_mode);
    assert_eq!(intent.payment.amount, assigned.quoted_price);
    assert_eq!(intent.payment.split.total, assigned.quoted_price);

    let (st, body) = call_app(
        &mut app,
        json_req(
            "POST",
            "/api/invoices/request",
            Some(&client_auth.token),
            Some(json!({
                "payment_id": intent.payment.id,
                "rfc": "XAXX010101000",
                "razon_social": "Público en General",
                "regimen_fiscal": "616",
                "uso_cfdi": "S01",
                "codigo_postal": "06600",
                "email": client_email
            })),
        ),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let invoice: InvoiceRecord = serde_json::from_slice(&body)?;
    assert_eq!(invoice.rfc, "XAXX010101000");

    // 10. Verificación final del detalle
    let (st, body) = call_app(
        &mut app,
        json_req("GET", &format!("/api/requests/{}", created_req.id), Some(&client_auth.token), None),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let detail: ServiceRequestDetailResponse = serde_json::from_slice(&body)?;
    assert_eq!(detail.offers.len(), 1);
    assert_eq!(detail.evidence.len(), 1);

    Ok(())
}
