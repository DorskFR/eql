use super::{
    data::{DeviceLogAccepted, DeviceLogUpload, DeviceSummary, SessionLog, SessionSummary},
    service,
};
use crate::{app::AppState, error::AppError};
use axum::{
    extract::{Path, State},
    http::StatusCode,
    routing::{get, post},
    Json, Router,
};

pub fn machine() -> Router<AppState> {
    Router::new().route("/api/v1/device-logs", post(upload))
}

pub fn page() -> Router<AppState> {
    Router::new()
        .route("/api/v1/devices", get(list))
        .route("/api/v1/devices/{device}/sessions", get(sessions))
        .route("/api/v1/devices/{device}/sessions/{session}", get(session))
}

async fn upload(
    State(state): State<AppState>,
    Json(upload): Json<DeviceLogUpload>,
) -> Result<(StatusCode, Json<DeviceLogAccepted>), AppError> {
    let accepted = service::store(&state.pool, state.now(), upload).await?;
    Ok((StatusCode::ACCEPTED, Json(accepted)))
}

async fn list(State(state): State<AppState>) -> Result<Json<Vec<DeviceSummary>>, AppError> {
    Ok(Json(service::list(&state.pool).await?))
}

async fn sessions(
    State(state): State<AppState>,
    Path(device): Path<String>,
) -> Result<Json<Vec<SessionSummary>>, AppError> {
    Ok(Json(service::sessions(&state.pool, &device).await?))
}

async fn session(
    State(state): State<AppState>,
    Path((device, session)): Path<(String, String)>,
) -> Result<Json<SessionLog>, AppError> {
    Ok(Json(
        service::session(&state.pool, &device, &session).await?,
    ))
}
