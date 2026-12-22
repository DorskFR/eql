use super::{
    data::{EventView, EventsAccepted},
    service,
};
use crate::{app::AppState, error::AppError, page::Page};
use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    routing::{get, post},
    Json, Router,
};
use eql_core::api::LogBatch;

pub fn public() -> Router<AppState> {
    Router::new().route("/api/v1/characters/{server}/{name}/events", get(list))
}

pub fn machine() -> Router<AppState> {
    Router::new().route("/api/v1/events", post(upload))
}

async fn upload(
    State(state): State<AppState>,
    Json(batch): Json<LogBatch>,
) -> Result<(StatusCode, Json<EventsAccepted>), AppError> {
    let accepted = service::store(&state.pool, batch).await?;
    Ok((StatusCode::CREATED, Json(accepted)))
}

async fn list(
    State(state): State<AppState>,
    Path((server, name)): Path<(String, String)>,
    Query(page): Query<Page>,
) -> Result<Json<Vec<EventView>>, AppError> {
    Ok(Json(
        service::list(&state.pool, &server, &name, &page).await?,
    ))
}
