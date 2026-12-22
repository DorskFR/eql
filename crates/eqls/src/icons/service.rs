use super::{cache::IconCache, data::SheetAccepted, resource, sheet};
use crate::error::AppError;
use axum::body::Bytes;
use sqlx::PgPool;
use std::sync::RwLock;

pub async fn store_sheet(
    pool: &PgPool,
    cache: &RwLock<IconCache>,
    number: u32,
    dds: &[u8],
) -> Result<SheetAccepted, AppError> {
    let cells = sheet::split_sheet(number, dds)?;
    let (ids, pngs): (Vec<i32>, Vec<Vec<u8>>) = cells.into_iter().unzip();
    resource::upsert(pool, &ids, &pngs).await?;
    cache
        .write()
        .expect("icon cache is not poisoned")
        .invalidate(&ids);

    tracing::info!(sheet = number, icons = ids.len(), "stored icon sheet");
    Ok(SheetAccepted {
        sheet: number,
        icons: ids.len(),
    })
}

pub async fn png(pool: &PgPool, cache: &RwLock<IconCache>, icon: i32) -> Result<Bytes, AppError> {
    if sheet::locate(icon).is_none() {
        return Err(AppError::NotFound);
    }
    let (cached, generation) = {
        let cache = cache.read().expect("icon cache is not poisoned");
        (cache.get(icon), cache.generation())
    };
    if let Some(png) = cached {
        return Ok(png);
    }
    let png = resource::find(pool, icon)
        .await?
        .map(Bytes::from)
        .ok_or(AppError::NotFound)?;
    cache
        .write()
        .expect("icon cache is not poisoned")
        .insert_loaded(icon, png.clone(), generation);
    Ok(png)
}
