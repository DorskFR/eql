use super::{
    data::{Bundle, LayoutBody, LayoutSummary, LayoutView},
    resource,
};
use crate::{error::AppError, skin};
use eql_core::layout::Style;
use sqlx::PgPool;

pub async fn list(pool: &PgPool) -> Result<Vec<LayoutSummary>, AppError> {
    Ok(resource::list(pool).await?)
}

pub async fn get(pool: &PgPool, name: &str) -> Result<LayoutView, AppError> {
    resource::find(pool, name).await?.ok_or(AppError::NotFound)
}

/// A layout with overlaps is still storable; the problems ride back so the
/// editor can flag them.
pub async fn store(pool: &PgPool, name: &str, body: LayoutBody) -> Result<LayoutView, AppError> {
    let name = name.trim();
    if name.is_empty() {
        return Err(AppError::EmptyLayoutName);
    }
    if body.screen_w <= 0 || body.screen_h <= 0 {
        return Err(AppError::BadScreen(body.screen_w, body.screen_h));
    }
    Ok(resource::upsert(pool, name, &body).await?)
}

pub async fn clone_default(pool: &PgPool, name: &str) -> Result<LayoutView, AppError> {
    let body = LayoutBody {
        screen_w: skin::TEMPLATE_WIDTH,
        screen_h: skin::TEMPLATE_HEIGHT,
        layout: skin::default_layout(),
        style: Style::default(),
    };
    store(pool, name, body).await
}

pub async fn clone_preset(pool: &PgPool, name: &str, preset: &str) -> Result<LayoutView, AppError> {
    let preset = skin::preset(preset).ok_or(AppError::NotFound)?;
    let body = LayoutBody {
        screen_w: preset.screen_w,
        screen_h: preset.screen_h,
        layout: preset.layout,
        style: preset.style,
    };
    store(pool, name, body).await
}

pub async fn delete(pool: &PgPool, name: &str) -> Result<(), AppError> {
    if !resource::delete(pool, name).await? {
        return Err(AppError::NotFound);
    }
    Ok(())
}

pub async fn bundle(
    pool: &PgPool,
    name: &str,
    skin_name: Option<String>,
) -> Result<Bundle, AppError> {
    let view = get(pool, name).await?;
    let requested = skin_name.filter(|s| !s.is_empty()).unwrap_or(view.name);
    let files = skin::generate_bundle(
        &view.layout,
        &requested,
        view.screen_w,
        view.screen_h,
        &view.style,
    )?;
    Ok(Bundle {
        skin: skin::sanitize_skin_name(&requested),
        zip: skin::zip_bundle(&files)?,
    })
}
