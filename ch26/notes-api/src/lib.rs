//! A JSON API for notes, built with axum 0.8.

mod error;

pub use error::ApiError;

use axum::extract::{DefaultBodyLimit, Path, Query, State};
use axum::http::{StatusCode, header};
use axum::response::IntoResponse;
use axum::routing::get;
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, RwLock};

#[derive(Debug, Clone, Serialize)]
pub struct Note {
    pub id: u64,
    pub title: String,
    pub body: String,
    pub tags: Vec<String>,
}

/// The request body for create and replace.
#[derive(Debug, Deserialize)]
pub struct NoteInput {
    pub title: String,
    #[serde(default)]
    pub body: String,
    #[serde(default)]
    pub tags: Vec<String>,
}

impl NoteInput {
    fn validate(&self) -> Result<(), ApiError> {
        let title_len = self.title.trim().chars().count();
        if title_len == 0 {
            return Err(ApiError::Validation("title must not be empty".into()));
        }
        if title_len > 200 {
            return Err(ApiError::Validation(
                "title is longer than 200".into(),
            ));
        }
        if self.body.chars().count() > 10_000 {
            return Err(ApiError::Validation("body is too long".into()));
        }
        if self.tags.len() > 10 {
            return Err(ApiError::Validation("at most 10 tags".into()));
        }
        Ok(())
    }
}

#[derive(Debug, Deserialize)]
pub struct ListParams {
    pub tag: Option<String>,
    pub limit: Option<usize>,
}

/// Shared state: cheap to clone, because everything inside is an `Arc`.
#[derive(Clone)]
pub struct AppState {
    notes: Arc<RwLock<BTreeMap<u64, Note>>>,
    next_id: Arc<AtomicU64>,
}

impl AppState {
    pub fn new() -> Self {
        AppState {
            notes: Arc::new(RwLock::new(BTreeMap::new())),
            next_id: Arc::new(AtomicU64::new(1)),
        }
    }
}

impl Default for AppState {
    fn default() -> Self {
        Self::new()
    }
}

async fn health() -> Json<Value> {
    Json(json!({ "status": "ok" }))
}

async fn list_notes(
    State(state): State<AppState>,
    Query(params): Query<ListParams>,
) -> Json<Vec<Note>> {
    let limit = params.limit.unwrap_or(50).min(100);
    let notes = state.notes.read().expect("notes lock poisoned");
    let selected = notes
        .values()
        .filter(|n| params.tag.as_ref().is_none_or(|t| n.tags.contains(t)))
        .take(limit)
        .cloned()
        .collect();
    Json(selected)
}

async fn create_note(
    State(state): State<AppState>,
    Json(input): Json<NoteInput>,
) -> Result<impl IntoResponse, ApiError> {
    input.validate()?;
    let id = state.next_id.fetch_add(1, Ordering::Relaxed);
    let note = Note {
        id,
        title: input.title.trim().to_string(),
        body: input.body,
        tags: input.tags,
    };
    state
        .notes
        .write()
        .expect("notes lock poisoned")
        .insert(id, note.clone());
    let location = format!("/notes/{id}");
    Ok((
        StatusCode::CREATED,
        [(header::LOCATION, location)],
        Json(note),
    ))
}

async fn get_note(
    State(state): State<AppState>,
    Path(id): Path<u64>,
) -> Result<Json<Note>, ApiError> {
    let notes = state.notes.read().expect("notes lock poisoned");
    notes
        .get(&id)
        .cloned()
        .map(Json)
        .ok_or(ApiError::NotFound(id))
}

async fn replace_note(
    State(state): State<AppState>,
    Path(id): Path<u64>,
    Json(input): Json<NoteInput>,
) -> Result<Json<Note>, ApiError> {
    input.validate()?;
    let mut notes = state.notes.write().expect("notes lock poisoned");
    let note = notes.get_mut(&id).ok_or(ApiError::NotFound(id))?;
    note.title = input.title.trim().to_string();
    note.body = input.body;
    note.tags = input.tags;
    Ok(Json(note.clone()))
}

async fn delete_note(
    State(state): State<AppState>,
    Path(id): Path<u64>,
) -> Result<StatusCode, ApiError> {
    let mut notes = state.notes.write().expect("notes lock poisoned");
    match notes.remove(&id) {
        Some(_) => Ok(StatusCode::NO_CONTENT),
        None => Err(ApiError::NotFound(id)),
    }
}

/// Builds the router. Used by `main` and by the tests.
pub fn app(state: AppState) -> Router {
    Router::new()
        .route("/health", get(health))
        .route("/notes", get(list_notes).post(create_note))
        .route(
            "/notes/{id}",
            get(get_note).put(replace_note).delete(delete_note),
        )
        .layer(DefaultBodyLimit::max(64 * 1024))
        .with_state(state)
}
