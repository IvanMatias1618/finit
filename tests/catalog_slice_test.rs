use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use axum::Router;
use Finite::application::catalog::{CatalogCategorySummary, CatalogResponse};
use Finite::application::router::catalog_routes;
use Finite::domain::pricing::{OkupoClickQuote, UrgencyTier};
use http_body_util::BodyExt;
use serde_json::json;
use tower::Service;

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

#[tokio::test]
async fn test_catalog_and_quote_http_slice() -> Result<(), Box<dyn std::error::Error>> {
    let mut app = Router::new().nest("/api", catalog_routes());

    // 1. Listar categorías
    let (status, body) = call_app(
        &mut app,
        Request::builder()
            .uri("/api/catalog/categories")
            .body(Body::empty())?,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let categories: Vec<CatalogCategorySummary> = serde_json::from_slice(&body)?;
    assert_eq!(categories.len(), 11);

    // 2. Catálogo completo y filtrado por categoría
    let (status, body) = call_app(
        &mut app,
        Request::builder()
            .uri("/api/catalog?category=plumbing")
            .body(Body::empty())?,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let catalog: CatalogResponse = serde_json::from_slice(&body)?;
    assert_eq!(catalog.categories.len(), 11);
    assert!(!catalog.tasks.is_empty());
    assert!(catalog.tasks.iter().all(|t| t.category_key == "plumbing"));

    // 3. Cotización Okupo-Clic con modo emergencia forzado
    let first_task = catalog.tasks[0].clone();
    let (status, body) = call_app(
        &mut app,
        Request::builder()
            .method("POST")
            .uri("/api/pricing/quote")
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(
                json!({
                    "task": first_task.task,
                    "force_urgent": true
                })
                .to_string(),
            ))?,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let quote: OkupoClickQuote = serde_json::from_slice(&body)?;
    assert_eq!(quote.tier, UrgencyTier::Urgent);
    assert_eq!(quote.unit_price, first_task.prices.urgent);
    assert_eq!(quote.split.total, first_task.prices.urgent);
    assert!(quote.split.collaborator_net > 0.0);
    assert!(quote.split.collaborator_net < quote.split.collaborator_gross);

    Ok(())
}
