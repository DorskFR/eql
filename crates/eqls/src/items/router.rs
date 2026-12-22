use super::{
    data::{ItemRecord, ItemSearch},
    service,
};
use crate::{app::AppState, error::AppError};
use axum::{
    extract::{Path, Query, State},
    routing::get,
    Json, Router,
};

pub fn public() -> Router<AppState> {
    Router::new()
        .route("/api/v1/items", get(search))
        .route("/api/v1/items/{key}", get(one))
}

async fn search(
    State(state): State<AppState>,
    Query(search): Query<ItemSearch>,
) -> Result<Json<Vec<ItemRecord>>, AppError> {
    Ok(Json(service::search(&state.pool, &search.q).await?))
}

async fn one(
    State(state): State<AppState>,
    Path(key): Path<String>,
) -> Result<Json<ItemRecord>, AppError> {
    Ok(Json(service::get(&state.pool, &key).await?))
}
