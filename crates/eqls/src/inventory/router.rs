use super::{
    data::{BisSlot, InventoryView, StatsView, UploadAccepted},
    service,
};
use crate::{app::AppState, characters::data::LoadoutQuery, error::AppError};
use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    routing::{get, post},
    Json, Router,
};
use eql_core::api::InventoryUpload;

pub fn public() -> Router<AppState> {
    Router::new()
        .route("/api/v1/characters/{server}/{name}/inventory", get(latest))
        .route("/api/v1/characters/{server}/{name}/stats", get(stats))
        .route("/api/v1/characters/{server}/{name}/bis", get(best_in_slot))
}

pub fn machine() -> Router<AppState> {
    Router::new().route("/api/v1/inventory", post(upload))
}

async fn upload(
    State(state): State<AppState>,
    Json(upload): Json<InventoryUpload>,
) -> Result<(StatusCode, Json<UploadAccepted>), AppError> {
    let accepted = service::store(&state.pool, state.now(), upload).await?;
    Ok((StatusCode::CREATED, Json(accepted)))
}

async fn latest(
    State(state): State<AppState>,
    Path((server, name)): Path<(String, String)>,
    Query(query): Query<LoadoutQuery>,
) -> Result<Json<InventoryView>, AppError> {
    let loadout = query.key();
    let view = service::latest(&state.pool, &server, &name, loadout.as_deref()).await?;
    Ok(Json(view))
}

async fn stats(
    State(state): State<AppState>,
    Path((server, name)): Path<(String, String)>,
    Query(query): Query<LoadoutQuery>,
) -> Result<Json<StatsView>, AppError> {
    let loadout = query.key();
    let view = service::stats(&state.pool, &server, &name, loadout.as_deref()).await?;
    Ok(Json(view))
}

async fn best_in_slot(
    State(state): State<AppState>,
    Path((server, name)): Path<(String, String)>,
    Query(query): Query<LoadoutQuery>,
) -> Result<Json<Vec<BisSlot>>, AppError> {
    let loadout = query.key();
    let slots = service::best_in_slot(&state.pool, &server, &name, loadout.as_deref()).await?;
    Ok(Json(slots))
}
