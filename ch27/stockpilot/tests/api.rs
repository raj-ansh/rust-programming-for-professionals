#![allow(clippy::unwrap_used)]

use axum::Router;
use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode, header};
use serde_json::{Value, json};
use std::sync::Arc;
use stockpilot::config::Secret;
use stockpilot::{AppState, app, db};
use tower::ServiceExt;

const TOKEN: &str = "test-token-0123456789abcdef-0123456789";

async fn test_app() -> Router {
    let pool = db::connect_memory().await.unwrap();
    app(AppState {
        repo: db::Repo::new(pool),
        api_token: Arc::new(Secret::new(TOKEN)),
    })
}

/// Sends a request; `token` None means no Authorization header.
async fn call(
    app: &Router,
    method: &str,
    uri: &str,
    token: Option<&str>,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let mut builder = Request::builder().method(method).uri(uri);
    if let Some(token) = token {
        builder =
            builder.header(header::AUTHORIZATION, format!("Bearer {token}"));
    }
    let request = match body {
        Some(json) => builder
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(json.to_string())),
        None => builder.body(Body::empty()),
    }
    .unwrap();

    let response = app.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    let value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (status, value)
}

async fn create(app: &Router, sku: &str, reorder_level: i64) {
    let body = json!({
        "sku": sku, "name": format!("Item {sku}"),
        "price_cents": 499, "reorder_level": reorder_level
    });
    let (status, _) =
        call(app, "POST", "/api/products", Some(TOKEN), Some(body)).await;
    assert_eq!(status, StatusCode::CREATED);
}

async fn move_stock(
    app: &Router,
    sku: &str,
    kind: &str,
    qty: i64,
) -> (StatusCode, Value) {
    let uri = format!("/api/products/{sku}/movements");
    let body = json!({ "kind": kind, "quantity": qty });
    call(app, "POST", &uri, Some(TOKEN), Some(body)).await
}

#[tokio::test]
async fn health_needs_no_token() {
    let app = test_app().await;
    let (status, body) = call(&app, "GET", "/health", None, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["status"], "ok");
}

#[tokio::test]
async fn api_requires_the_right_bearer_token() {
    let app = test_app().await;
    let (status, body) = call(&app, "GET", "/api/products", None, None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(body["error"], "missing or invalid API token");

    let wrong = "x".repeat(TOKEN.len());
    let (status, _) =
        call(&app, "GET", "/api/products", Some(&wrong), None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    let (status, _) =
        call(&app, "GET", "/api/products", Some(TOKEN), None).await;
    assert_eq!(status, StatusCode::OK);

    // Unknown paths are 404 even without a token (route_layer).
    let (status, _) = call(&app, "GET", "/api/nope", None, None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn products_are_validated_and_unique() {
    let app = test_app().await;
    create(&app, "MUG-1", 5).await;

    let dup = json!({ "sku": "MUG-1", "name": "Again", "price_cents": 1 });
    let (status, body) =
        call(&app, "POST", "/api/products", Some(TOKEN), Some(dup)).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(body["error"], "product MUG-1 already exists");

    let bad = json!({ "sku": "mug 2", "name": "Mug", "price_cents": 1 });
    let (status, _) =
        call(&app, "POST", "/api/products", Some(TOKEN), Some(bad)).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);

    let (status, product) =
        call(&app, "GET", "/api/products/MUG-1", Some(TOKEN), None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(product["on_hand"], 0);
    assert_eq!(product["reorder_level"], 5);
}

#[tokio::test]
async fn movements_change_stock_and_never_go_negative() {
    let app = test_app().await;
    create(&app, "LMP-001", 3).await;

    let (status, body) = move_stock(&app, "LMP-001", "receive", 10).await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(body["on_hand"], 10);

    let (_, body) = move_stock(&app, "LMP-001", "ship", 4).await;
    assert_eq!(body["on_hand"], 6);
    assert_eq!(body["movement"]["delta"], -4);

    let (status, body) = move_stock(&app, "LMP-001", "ship", 7).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(body["error"], "insufficient stock: 6 available");

    let (status, _) = move_stock(&app, "LMP-001", "ship", 0).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    let (status, _) = move_stock(&app, "NOPE-1", "receive", 1).await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let uri = "/api/products/LMP-001/movements";
    let (_, history) = call(&app, "GET", uri, Some(TOKEN), None).await;
    let deltas: Vec<i64> = history
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["delta"].as_i64().unwrap())
        .collect();
    assert_eq!(deltas, [-4, 10]); // newest first; the failed ship left no trace
}

#[tokio::test]
async fn low_stock_report_tracks_reorder_levels() {
    let app = test_app().await;
    create(&app, "DSK-7", 2).await; // on hand 0 <= 2: low
    create(&app, "PEN-9", 5).await; // on hand 0 <= 5: low, bigger shortfall
    move_stock(&app, "DSK-7", "receive", 10).await; // no longer low

    let (status, report) =
        call(&app, "GET", "/api/reports/low-stock", Some(TOKEN), None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(report.as_array().unwrap().len(), 1);
    assert_eq!(report[0]["sku"], "PEN-9");
    assert_eq!(report[0]["suggested_order"], 10);

    let (_, low) =
        call(&app, "GET", "/api/products?low=true", Some(TOKEN), None).await;
    assert_eq!(low.as_array().unwrap().len(), 1);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn concurrent_shipments_cannot_oversell() {
    let app = test_app().await;
    create(&app, "MUG-1", 0).await;
    move_stock(&app, "MUG-1", "receive", 10).await;

    let mut tasks = tokio::task::JoinSet::new();
    for _ in 0..25 {
        let app = app.clone();
        tasks
            .spawn(async move { move_stock(&app, "MUG-1", "ship", 1).await.0 });
    }
    let (mut shipped, mut refused) = (0, 0);
    while let Some(result) = tasks.join_next().await {
        match result.unwrap() {
            StatusCode::CREATED => shipped += 1,
            StatusCode::CONFLICT => refused += 1,
            other => panic!("unexpected status {other}"),
        }
    }
    assert_eq!((shipped, refused), (10, 15));

    let (_, product) =
        call(&app, "GET", "/api/products/MUG-1", Some(TOKEN), None).await;
    assert_eq!(product["on_hand"], 0);
}
