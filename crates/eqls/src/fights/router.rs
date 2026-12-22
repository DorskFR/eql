use super::{
    data::{FightView, FightsAccepted, FightsUpload},
    service,
};
use crate::{app::AppState, error::AppError, page::Page};
use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    routing::{get, post},
    Json, Router,
};

pub fn public() -> Router<AppState> {
    Router::new().route("/api/v1/characters/{server}/{name}/fights", get(list))
}

pub fn machine() -> Router<AppState> {
    Router::new().route("/api/v1/fights", post(upload))
}

async fn upload(
    State(state): State<AppState>,
    Json(upload): Json<FightsUpload>,
) -> Result<(StatusCode, Json<FightsAccepted>), AppError> {
    let accepted = service::store(&state.pool, upload).await?;
    Ok((StatusCode::CREATED, Json(accepted)))
}

async fn list(
    State(state): State<AppState>,
    Path((server, name)): Path<(String, String)>,
    Query(page): Query<Page>,
) -> Result<Json<Vec<FightView>>, AppError> {
    Ok(Json(
        service::list(&state.pool, &server, &name, &page).await?,
    ))
}
