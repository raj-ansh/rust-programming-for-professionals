//! StockPilot: an inventory service (axum + sqlx + tracing).

pub mod auth;
pub mod config;
pub mod db;
pub mod error;
pub mod routes;

use axum::extract::DefaultBodyLimit;
use axum::routing::get;
use axum::{Router, middleware};
use std::sync::Arc;
use tower_http::trace::TraceLayer;

/// Shared by every request. Cheap to clone.
#[derive(Clone)]
pub struct AppState {
    pub repo: db::Repo,
    pub api_token: Arc<config::Secret>,
}

/// The complete application. Used by `main` and by the tests.
pub fn app(state: AppState) -> Router {
    let api = Router::new()
        .route(
            "/products",
            get(routes::list_products).post(routes::create_product),
        )
        .route("/products/{sku}", get(routes::get_product))
        .route(
            "/products/{sku}/movements",
            get(routes::list_movements).post(routes::record_movement),
        )
        .route("/reports/low-stock", get(routes::low_stock))
        // route_layer: runs only for matched routes, so unknown paths
        // stay 404 instead of 401.
        .route_layer(middleware::from_fn_with_state(
            state.clone(),
            auth::require_token,
        ));

    Router::new()
        .route("/health", get(routes::health))
        .nest("/api", api)
        .layer(DefaultBodyLimit::max(64 * 1024))
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}
