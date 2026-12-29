use axum::body::Body;
use axum::http::{Request, StatusCode};
use axum::Router;
use Finite::application::router::{catalog_routes, payment_routes};
use http_body_util::BodyExt;
use tower::Service;

#[tokio::test]
async fn test_payment_webhook_stub_and_catalog_routes() -> Result<(), Box<dyn std::error::Error>> {
    let mut app = Router::new()
        .nest("/api", catalog_routes().merge(payment_routes()));

    // Catalog route responds OK
    let res = app
        .call(
            Request::builder()
                .uri("/api/catalog/categories")
                .body(Body::empty())?,
        )
        .await?;
    assert_eq!(res.status(), StatusCode::OK);

    // Conekta webhook explicitly responds 501 Not Implemented until configured
    let res = app
        .call(
            Request::builder()
                .method("POST")
                .uri("/api/payments/webhook/conekta")
                .body(Body::empty())?,
        )
        .await?;
    assert_eq!(res.status(), StatusCode::NOT_IMPLEMENTED);
    let body = res.into_body().collect().await?.to_bytes();
    let text = String::from_utf8_lossy(&body);
    assert!(text.contains("tareasHumanas/pagos-conekta"));

    Ok(())
}
