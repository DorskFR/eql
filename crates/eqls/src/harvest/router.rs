use super::{
    data::{HarvestAccepted, HarvestView},
    service,
};
use crate::{app::AppState, error::AppError};
use axum::{
    extract::{DefaultBodyLimit, Path, State},
    http::StatusCode,
    routing::{get, post},
    Json, Router,
};
use eql_core::api::{HarvestDoc, HARVEST_BODY_LIMIT};

pub fn public() -> Router<AppState> {
    Router::new().route(
        "/api/v1/characters/{server}/{name}/harvest/{kind}",
        get(latest),
    )
}

pub fn machine() -> Router<AppState> {
    Router::new().route(
        "/api/v1/harvest",
        post(upload).layer(DefaultBodyLimit::max(HARVEST_BODY_LIMIT)),
    )
}

async fn upload(
    State(state): State<AppState>,
    Json(upload): Json<HarvestDoc>,
) -> Result<(StatusCode, Json<HarvestAccepted>), AppError> {
    let accepted = service::store(&state.pool, state.now(), upload).await?;
    Ok((StatusCode::CREATED, Json(accepted)))
}

async fn latest(
    State(state): State<AppState>,
    Path((server, name, kind)): Path<(String, String, String)>,
) -> Result<Json<HarvestView>, AppError> {
    let view = service::latest(&state.pool, &server, &name, &kind).await?;
    Ok(Json(view))
}
