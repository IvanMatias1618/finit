use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use dotenvy::dotenv;
use Finite::application::api_structs::{
    AuthResponse, CollaboratorDetailResponse, CollaboratorStatusResponse, DocumentUploadResponse,
    PendingCollaboratorSummary,
};
use Finite::application::router::create_app;
use Finite::domain::colaborator::{Colaborator, VerifyStatus};
use Finite::domain::documentation::ImageType;
use Finite::domain::user::{Rol, User, CURRENT_TERMS_VERSION};
use Finite::repository::bussines_repository::BussinesRepository;
use Finite::repository::collaborator_repository::CollaboratorRepository;
use Finite::repository::password_reset_repository::PasswordResetRepository;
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

async fn call_app(app: &mut axum::Router, req: Request<Body>) -> (StatusCode, bytes::Bytes) {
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

fn json_req(method: &str, uri: &str, token: Option<&str>, body: Value) -> Request<Body> {
    let mut builder = Request::builder()
        .method(method)
        .uri(uri)
        .header(header::CONTENT_TYPE, "application/json");
    if let Some(t) = token {
        builder = builder.header(header::AUTHORIZATION, format!("Bearer {}", t));
    }
    builder.body(Body::from(body.to_string())).unwrap()
}

fn multipart_doc_req(token: &str, doc_type: &str, filename: &str, bytes: &[u8]) -> Request<Body> {
    let boundary = "----OkupoTestBoundary";
    let mut body = Vec::new();
    body.extend_from_slice(
        format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"doc_type\"\r\n\r\n{doc_type}\r\n"
        )
        .as_bytes(),
    );
    body.extend_from_slice(
        format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{filename}\"\r\nContent-Type: image/jpeg\r\n\r\n"
        )
        .as_bytes(),
    );
    body.extend_from_slice(bytes);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());

    Request::builder()
        .method("POST")
        .uri("/api/collaborator/documents")
        .header(header::AUTHORIZATION, format!("Bearer {}", token))
        .header(
            header::CONTENT_TYPE,
            format!("multipart/form-data; boundary={boundary}"),
        )
        .body(Body::from(body))
        .unwrap()
}

#[tokio::test]
#[ignore = "Requiere PostgreSQL en localhost:5432"]
async fn test_collaborator_onboarding_and_admin_review_flow(
) -> Result<(), Box<dyn std::error::Error>> {
    let pool = setup_test_pool().await?;
    let user_repo = UserRepository::new(pool.clone());
    let colab_repo = CollaboratorRepository::new(pool.clone());
    let business_repo = BussinesRepository::new(pool.clone());
    let reset_repo = PasswordResetRepository::new(pool.clone());

    let mut app = create_app(user_repo.clone(), colab_repo, business_repo, reset_repo);

    // 1. Registrar usuario cliente y crear admin de prueba
    let uid = Uuid::new_v4();
    let client_email = format!("colab_{}@example.com", uid);
    let admin_email = format!("admin_{}@example.com", uid);

    let (st, body) = call_app(
        &mut app,
        json_req(
            "POST",
            "/api/auth/register",
            None,
            json!({
                "name": "Técnico Prueba",
                "email": client_email,
                "password": "Password123!",
                "terms_accepted": true
            }),
        ),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let client_auth: AuthResponse = serde_json::from_slice(&body)?;

    let mut admin = User::new_with_terms(
        "Admin Test".to_string(),
        "AdminPass123!".to_string(),
        admin_email.clone(),
        CURRENT_TERMS_VERSION,
    )
    .await?;
    admin.rol = Rol::Admin;
    user_repo.create(&admin).await?;

    let (st, body) = call_app(
        &mut app,
        json_req(
            "POST",
            "/api/auth/login",
            None,
            json!({ "email": admin_email, "password": "AdminPass123!" }),
        ),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let admin_auth: AuthResponse = serde_json::from_slice(&body)?;

    // 2. Iniciar onboarding
    let (st, body) = call_app(
        &mut app,
        Request::builder()
            .method("POST")
            .uri("/api/collaborator/onboard")
            .header(header::AUTHORIZATION, format!("Bearer {}", client_auth.token))
            .body(Body::empty())?,
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let colab: Colaborator = serde_json::from_slice(&body)?;
    assert_eq!(colab.state, VerifyStatus::BussinesLayout);

    // 3. Registrar negocio y facilidades
    let (st, _) = call_app(
        &mut app,
        json_req(
            "POST",
            "/api/collaborator/business",
            Some(&client_auth.token),
            json!({
                "name": "Plomería Central",
                "address": "Av. Reforma 123",
                "category": "Plumbing",
                "services": [],
                "inventory": "Llaves y refacciones"
            }),
        ),
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    let (st, _) = call_app(
        &mut app,
        json_req(
            "PUT",
            "/api/collaborator/business/facilities",
            Some(&client_auth.token),
            json!({
                "schedule": "Lun-Vie 9-18",
                "transport": "Moto",
                "coverage": "CDMX Centro",
                "coordinates": "19.4326,-99.1332"
            }),
        ),
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    // 4. Archivo inválido rechazado por magic bytes
    let (st, _) = call_app(
        &mut app,
        multipart_doc_req(&client_auth.token, "ine", "fake.jpg", b"not-a-real-image"),
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);

    // 5. Subir documentos uno por uno: solo pasa a WaitingRevision al subir el 4to
    let valid_jpg = [0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10];
    for (idx, doc_type) in ["ine", "carta_policia", "comprobante_domicilio", "selfie"]
        .iter()
        .enumerate()
    {
        let (st, body) = call_app(
            &mut app,
            multipart_doc_req(&client_auth.token, doc_type, "doc.jpg", &valid_jpg),
        )
        .await;
        assert_eq!(st, StatusCode::OK);
        let resp: DocumentUploadResponse = serde_json::from_slice(&body)?;
        if idx < 3 {
            assert_eq!(resp.current_state, VerifyStatus::InformationLayout);
            assert!(!resp.missing_documents.is_empty());
        } else {
            assert_eq!(resp.current_state, VerifyStatus::WaitingRevision);
            assert!(resp.missing_documents.is_empty());
            assert_eq!(resp.uploaded_documents.len(), 4);
        }
    }

    // 6. Status refleja los 4 documentos
    let (st, body) = call_app(
        &mut app,
        Request::builder()
            .uri("/api/collaborator/status")
            .header(header::AUTHORIZATION, format!("Bearer {}", client_auth.token))
            .body(Body::empty())?,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let status_resp: CollaboratorStatusResponse = serde_json::from_slice(&body)?;
    assert_eq!(status_resp.uploaded_documents.len(), 4);
    assert!(status_resp.missing_documents.is_empty());

    // 7. Admin ve pendiente y detalle
    let (st, body) = call_app(
        &mut app,
        Request::builder()
            .uri("/api/admin/collaborators/pending")
            .header(header::AUTHORIZATION, format!("Bearer {}", admin_auth.token))
            .body(Body::empty())?,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let pending: Vec<PendingCollaboratorSummary> = serde_json::from_slice(&body)?;
    assert!(pending.iter().any(|p| p.id == colab.id));

    let (st, body) = call_app(
        &mut app,
        Request::builder()
            .uri(format!("/api/admin/collaborators/{}", colab.id))
            .header(header::AUTHORIZATION, format!("Bearer {}", admin_auth.token))
            .body(Body::empty())?,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let detail: CollaboratorDetailResponse = serde_json::from_slice(&body)?;
    assert_eq!(detail.documents.len(), 4);

    // 8. Rechazo persiste motivo y auditoría
    let (st, body) = call_app(
        &mut app,
        json_req(
            "POST",
            &format!("/api/admin/collaborators/{}/reject", colab.id),
            Some(&admin_auth.token),
            json!({ "reason": "INE borrosa" }),
        ),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let rejected: Colaborator = serde_json::from_slice(&body)?;
    assert_eq!(rejected.state, VerifyStatus::Rejected);
    assert_eq!(rejected.rejection_reason.as_deref(), Some("INE borrosa"));
    assert_eq!(rejected.reviewed_by, Some(admin.id));

    // 9. Re-subir INE limpia el rechazo y vuelve a WaitingRevision
    let (st, body) = call_app(
        &mut app,
        multipart_doc_req(&client_auth.token, "ine", "ine_clara.jpg", &valid_jpg),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let reupload: DocumentUploadResponse = serde_json::from_slice(&body)?;
    assert_eq!(reupload.current_state, VerifyStatus::WaitingRevision);

    // 10. Aprobar eleva rol a Collaborator y limpia rejection_reason
    let (st, body) = call_app(
        &mut app,
        Request::builder()
            .method("POST")
            .uri(format!("/api/admin/collaborators/{}/approve", colab.id))
            .header(header::AUTHORIZATION, format!("Bearer {}", admin_auth.token))
            .body(Body::empty())?,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let approved: Colaborator = serde_json::from_slice(&body)?;
    assert_eq!(approved.state, VerifyStatus::Verified);
    assert!(approved.rejection_reason.is_none());

    let updated_user = user_repo
        .find_by_id(Uuid::parse_str(&client_auth.user_id)?)
        .await?
        .expect("User exists");
    assert_eq!(updated_user.rol, Rol::Collaborator);

    // Limpieza de archivos de prueba y registros
    for doc_type in ImageType::REQUIRED {
        if let Some(path) =
            Finite::domain::documentation::Writter::find_document_file(colab.id, doc_type).await
        {
            let _ = tokio::fs::remove_file(path).await;
        }
    }
    user_repo.delete_by_id(updated_user.id).await?;
    user_repo.delete_by_id(admin.id).await?;

    Ok(())
}
