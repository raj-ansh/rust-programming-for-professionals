//! HTTP handlers: extract, validate, call the repository, respond.

use crate::AppState;
use crate::db::{LowStockLine, Movement, NewProduct, Product};
use crate::error::ApiError;
use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::{StatusCode, header};
use axum::response::IntoResponse;
use serde::Deserialize;
use serde_json::{Value, json};

const MAX_QUANTITY: u64 = 1_000_000;

pub async fn health(
    State(state): State<AppState>,
) -> (StatusCode, Json<Value>) {
    match state.repo.ping().await {
        Ok(()) => (StatusCode::OK, Json(json!({ "status": "ok" }))),
        Err(e) => {
            tracing::error!(error = %e, "health check failed");
            let body = Json(json!({ "status": "unavailable" }));
            (StatusCode::SERVICE_UNAVAILABLE, body)
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct ListParams {
    #[serde(default)]
    low: bool,
}

pub async fn list_products(
    State(state): State<AppState>,
    Query(params): Query<ListParams>,
) -> Result<Json<Vec<Product>>, ApiError> {
    Ok(Json(state.repo.list_products(params.low).await?))
}

fn validate_product(p: &NewProduct) -> Result<(), ApiError> {
    let invalid = |msg: &str| Err(ApiError::Validation(msg.to_string()));
    let sku_ok = (3..=20).contains(&p.sku.len())
        && p.sku.starts_with(|c: char| c.is_ascii_uppercase())
        && p.sku
            .chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '-');
    if !sku_ok {
        return invalid(
            "sku must be 3-20 characters: A-Z, 0-9, '-', starting with a letter",
        );
    }
    if !(1..=120).contains(&p.name.chars().count()) {
        return invalid("name must be 1-120 characters");
    }
    if !(0..=10_000_000_000).contains(&p.price_cents) {
        return invalid("price_cents must be between 0 and 10000000000");
    }
    if !(0..=1_000_000).contains(&p.reorder_level) {
        return invalid("reorder_level must be between 0 and 1000000");
    }
    Ok(())
}

pub async fn create_product(
    State(state): State<AppState>,
    Json(mut input): Json<NewProduct>,
) -> Result<impl IntoResponse, ApiError> {
    input.name = input.name.trim().to_string();
    validate_product(&input)?;
    let product = state.repo.create_product(&input).await?;
    tracing::info!(sku = %product.sku, "product created");
    let location = format!("/api/products/{}", product.sku);
    Ok((
        StatusCode::CREATED,
        [(header::LOCATION, location)],
        Json(product),
    ))
}

pub async fn get_product(
    State(state): State<AppState>,
    Path(sku): Path<String>,
) -> Result<Json<Product>, ApiError> {
    Ok(Json(state.repo.get_product(&sku).await?))
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MovementKind {
    Receive,
    Ship,
    Adjust,
}

impl MovementKind {
    fn as_str(self) -> &'static str {
        match self {
            MovementKind::Receive => "receive",
            MovementKind::Ship => "ship",
            MovementKind::Adjust => "adjust",
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct MovementInput {
    kind: MovementKind,
    quantity: i64,
    #[serde(default)]
    note: String,
}

/// Turns a movement request into a signed stock change.
fn movement_delta(input: &MovementInput) -> Result<i64, ApiError> {
    let invalid = |msg: &str| Err(ApiError::Validation(msg.to_string()));
    if input.quantity.unsigned_abs() > MAX_QUANTITY {
        return invalid("quantity is too large");
    }
    if input.note.chars().count() > 200 {
        return invalid("note must be at most 200 characters");
    }
    match input.kind {
        MovementKind::Receive | MovementKind::Ship if input.quantity <= 0 => {
            invalid("quantity must be positive for receive and ship")
        }
        MovementKind::Adjust if input.quantity == 0 => {
            invalid("adjust quantity must not be zero")
        }
        MovementKind::Receive | MovementKind::Adjust => Ok(input.quantity),
        MovementKind::Ship => Ok(-input.quantity),
    }
}

pub async fn record_movement(
    State(state): State<AppState>,
    Path(sku): Path<String>,
    Json(input): Json<MovementInput>,
) -> Result<impl IntoResponse, ApiError> {
    let delta = movement_delta(&input)?;
    let (movement, on_hand) = state
        .repo
        .record_movement(&sku, delta, input.kind.as_str(), input.note.trim())
        .await?;
    tracing::info!(%sku, delta, on_hand, kind = input.kind.as_str(), "stock moved");
    Ok((
        StatusCode::CREATED,
        Json(json!({ "movement": movement, "on_hand": on_hand })),
    ))
}

#[derive(Debug, Deserialize)]
pub struct HistoryParams {
    limit: Option<i64>,
}

pub async fn list_movements(
    State(state): State<AppState>,
    Path(sku): Path<String>,
    Query(params): Query<HistoryParams>,
) -> Result<Json<Vec<Movement>>, ApiError> {
    let limit = params.limit.unwrap_or(20).clamp(1, 100);
    Ok(Json(state.repo.list_movements(&sku, limit).await?))
}

pub async fn low_stock(
    State(state): State<AppState>,
) -> Result<Json<Vec<LowStockLine>>, ApiError> {
    Ok(Json(state.repo.low_stock().await?))
}
