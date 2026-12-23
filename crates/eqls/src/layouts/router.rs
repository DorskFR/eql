use super::{
    data::{BundleQuery, LayoutBody, LayoutSummary, LayoutView},
    service,
};
use crate::{app::AppState, error::AppError, skin};
use axum::{
    extract::{Path, Query, State},
    http::{header, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post, put},
    Json, Router,
};

pub fn public() -> Router<AppState> {
    Router::new()
        .route("/api/v1/layouts", get(list))
        .route("/api/v1/layouts/{name}", get(one))
        .route("/api/v1/layouts/{name}/bundle", get(bundle))
        .route("/api/v1/layout-windows", get(windows))
        .route("/api/v1/layout-presets", get(presets))
}

pub fn save() -> Router<AppState> {
    Router::new().route("/api/v1/layouts/{name}", put(store))
}

pub fn page() -> Router<AppState> {
    Router::new()
        .route("/api/v1/layouts/{name}", axum::routing::delete(remove))
        .route("/api/v1/layouts/{name}/clone-default", post(clone_default))
        .route("/api/v1/layouts/{name}/clone/{preset}", post(clone_preset))
}

async fn list(State(state): State<AppState>) -> Result<Json<Vec<LayoutSummary>>, AppError> {
    Ok(Json(service::list(&state.pool).await?))
}

async fn windows() -> Json<Vec<&'static str>> {
    Json(skin::template_windows().collect())
}

async fn presets() -> Json<Vec<&'static str>> {
    Json(skin::preset_names().collect())
}

async fn one(
    State(state): State<AppState>,
    Path(name): Path<String>,
) -> Result<Json<LayoutView>, AppError> {
    Ok(Json(service::get(&state.pool, &name).await?))
}

async fn store(
    State(state): State<AppState>,
    Path(name): Path<String>,
    Json(body): Json<LayoutBody>,
) -> Result<Json<LayoutView>, AppError> {
    Ok(Json(service::store(&state.pool, &name, body).await?))
}

async fn clone_default(
    State(state): State<AppState>,
    Path(name): Path<String>,
) -> Result<Json<LayoutView>, AppError> {
    Ok(Json(service::clone_default(&state.pool, &name).await?))
}

async fn clone_preset(
    State(state): State<AppState>,
    Path((name, preset)): Path<(String, String)>,
) -> Result<Json<LayoutView>, AppError> {
    Ok(Json(
        service::clone_preset(&state.pool, &name, &preset).await?,
    ))
}

async fn remove(
    State(state): State<AppState>,
    Path(name): Path<String>,
) -> Result<StatusCode, AppError> {
    service::delete(&state.pool, &name).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn bundle(
    State(state): State<AppState>,
    Path(name): Path<String>,
    Query(query): Query<BundleQuery>,
) -> Result<Response, AppError> {
    let bundle = service::bundle(&state.pool, &name, query.skin).await?;
    let headers = [
        (header::CONTENT_TYPE, "application/zip".to_string()),
        (
            header::CONTENT_DISPOSITION,
            format!("attachment; filename=\"{}.zip\"", bundle.skin),
        ),
    ];
    Ok((headers, bundle.zip).into_response())
}
