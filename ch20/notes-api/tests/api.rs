use axum::Router;
use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode, header};
use notes_api::{AppState, app};
use serde_json::{Value, json};
use tower::ServiceExt; // for `oneshot`

/// Sends one request to the router and returns (status, body as JSON).
async fn send(
    app: &Router,
    method: &str,
    uri: &str,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let builder = Request::builder().method(method).uri(uri);
    let request = match body {
        Some(json) => builder
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(json.to_string())),
        None => builder.body(Body::empty()),
    }
    .expect("valid request");

    let response = app.clone().oneshot(request).await.expect("infallible");
    let status = response.status();
    let bytes = to_bytes(response.into_body(), usize::MAX)
        .await
        .expect("body");
    let value = if bytes.is_empty() {
        Value::Null
    } else {
        let text = || Value::String(String::from_utf8_lossy(&bytes).into());
        serde_json::from_slice(&bytes).unwrap_or_else(|_| text())
    };
    (status, value)
}

#[tokio::test]
async fn create_then_fetch() {
    let app = app(AppState::new());
    let (status, created) = send(
        &app,
        "POST",
        "/notes",
        Some(json!({ "title": "  Restock mugs ", "tags": ["purchasing"] })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(created["id"], 1);
    assert_eq!(created["title"], "Restock mugs"); // trimmed

    let (status, fetched) = send(&app, "GET", "/notes/1", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(fetched, created);
}

#[tokio::test]
async fn validation_errors_are_422_with_a_message() {
    let app = app(AppState::new());
    let (status, body) =
        send(&app, "POST", "/notes", Some(json!({ "title": "   " }))).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body, json!({ "error": "title must not be empty" }));
}

#[tokio::test]
async fn missing_notes_are_404() {
    let app = app(AppState::new());
    let (status, body) = send(&app, "GET", "/notes/99", None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(body["error"], "note 99 not found");
}

#[tokio::test]
async fn list_filters_by_tag_and_delete_removes() {
    let app = app(AppState::new());
    for (title, tag) in [("A", "work"), ("B", "home"), ("C", "work")] {
        let note = json!({ "title": title, "tags": [tag] });
        send(&app, "POST", "/notes", Some(note)).await;
    }
    let (_, work) = send(&app, "GET", "/notes?tag=work", None).await;
    let titles: Vec<&str> = work
        .as_array()
        .expect("array")
        .iter()
        .map(|n| n["title"].as_str().expect("title"))
        .collect();
    assert_eq!(titles, ["A", "C"]);

    let (status, _) = send(&app, "DELETE", "/notes/1", None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (status, _) = send(&app, "GET", "/notes/1", None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn malformed_json_is_rejected_by_the_extractor() {
    let app = app(AppState::new());
    let request = Request::builder()
        .method("POST")
        .uri("/notes")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from("{not json"))
        .expect("valid request");
    let response = app.oneshot(request).await.expect("infallible");
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
}
