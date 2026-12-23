use crate::{icons::IconError, skin::SkinError};
use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("missing or wrong upload key")]
    Unauthorized,
    #[error("this device may look, but not change anything or read the device logs")]
    DeviceNotListed,
    #[error("only the web page itself may do this")]
    ForeignOrigin,
    #[error("character and server must not be empty")]
    EmptyIdentity,
    #[error("inventory upload must contain at least one entry")]
    EmptyEntries,
    #[error("log batch must contain at least one event")]
    EmptyEvents,
    #[error("harvest doc must not be null")]
    EmptyHarvestDoc,
    #[error("fight upload must contain at least one fight")]
    EmptyFights,
    #[error("unusable fight: {0}")]
    BadFight(String),
    #[error("unknown harvest kind {0}")]
    UnknownHarvestKind(String),
    #[error("before={0} is not an rfc3339 timestamp")]
    BadCursor(String),
    #[error("captured_at {0} is not a valid unix timestamp")]
    BadCapturedAt(i64),
    #[error("device and session must not be empty")]
    EmptyDevice,
    #[error("a device log upload must contain at least one line")]
    EmptyLogLines,
    #[error("layout name must not be empty")]
    EmptyLayoutName,
    #[error("screen size must be positive, got {0}x{1}")]
    BadScreen(i32, i32),
    #[error(transparent)]
    Skin(#[from] SkinError),
    #[error(transparent)]
    Icon(#[from] IconError),
    #[error("no inventory snapshot for that character")]
    NotFound,
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let status = match self {
            AppError::Unauthorized | AppError::DeviceNotListed => StatusCode::UNAUTHORIZED,
            AppError::ForeignOrigin => StatusCode::FORBIDDEN,
            AppError::EmptyIdentity
            | AppError::EmptyEntries
            | AppError::EmptyEvents
            | AppError::EmptyHarvestDoc
            | AppError::EmptyFights
            | AppError::BadFight(_)
            | AppError::UnknownHarvestKind(_)
            | AppError::BadCapturedAt(_)
            | AppError::EmptyLayoutName
            | AppError::EmptyDevice
            | AppError::EmptyLogLines
            | AppError::BadScreen(_, _)
            | AppError::Skin(_)
            | AppError::Icon(_)
            | AppError::BadCursor(_) => StatusCode::UNPROCESSABLE_ENTITY,
            AppError::NotFound => StatusCode::NOT_FOUND,
            AppError::Database(ref err) => {
                tracing::error!(%err, "database error");
                StatusCode::SERVICE_UNAVAILABLE
            }
        };
        let message = match self {
            AppError::Database(_) => "database unavailable".to_string(),
            other => other.to_string(),
        };
        (status, Json(serde_json::json!({ "error": message }))).into_response()
    }
}
