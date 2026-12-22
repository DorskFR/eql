use super::{data::SheetAccepted, service};
use crate::{app::AppState, error::AppError};
use axum::{
    body::Bytes,
    extract::{DefaultBodyLimit, Path, State},
    http::header,
    response::{IntoResponse, Response},
    routing::{get, put},
    Json, Router,
};

const SHEET_LIMIT: usize = 1024 * 1024;

pub fn public() -> Router<AppState> {
    Router::new().route("/api/v1/icons/{file}", get(png))
}

pub fn machine() -> Router<AppState> {
    Router::new().route(
        "/api/v1/icons/sheets/{sheet}",
        put(upload).layer(DefaultBodyLimit::max(SHEET_LIMIT)),
    )
}

async fn upload(
    State(state): State<AppState>,
    Path(sheet): Path<u32>,
    dds: Bytes,
) -> Result<Json<SheetAccepted>, AppError> {
    let accepted = service::store_sheet(&state.pool, &state.icons, sheet, &dds).await?;
    Ok(Json(accepted))
}

/// A path capture cannot carry a literal suffix in axum, so `624.png` arrives
/// whole and the extension is stripped here.
async fn png(
    State(state): State<AppState>,
    Path(file): Path<String>,
) -> Result<Response, AppError> {
    let icon: i32 = file
        .strip_suffix(".png")
        .and_then(|icon| icon.parse().ok())
        .ok_or(AppError::NotFound)?;
    let png = service::png(&state.pool, &state.icons, icon).await?;
    let headers = [
        (header::CONTENT_TYPE, "image/png".to_string()),
        (
            header::CACHE_CONTROL,
            "public, max-age=31536000, immutable".to_string(),
        ),
        (header::ETAG, format!("\"icon-{icon}\"")),
    ];
    Ok((headers, png).into_response())
}
