use super::{
    data::{CharacterSummary, CharacterView},
    service,
};
use crate::{app::AppState, error::AppError};
use axum::{
    extract::{Path, State},
    routing::get,
    Json, Router,
};

pub fn public() -> Router<AppState> {
    Router::new()
        .route("/api/v1/characters", get(list))
        .route("/api/v1/characters/{server}/{name}", get(one))
}

async fn list(State(state): State<AppState>) -> Result<Json<Vec<CharacterSummary>>, AppError> {
    Ok(Json(service::list(&state.pool).await?))
}

async fn one(
    State(state): State<AppState>,
    Path((server, name)): Path<(String, String)>,
) -> Result<Json<CharacterView>, AppError> {
    Ok(Json(service::get(&state.pool, &server, &name).await?))
}
