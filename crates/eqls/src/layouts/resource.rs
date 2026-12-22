use super::data::{LayoutBody, LayoutSummary, LayoutView};
use eql_core::layout::{Layout, Style};
use sqlx::{postgres::PgRow, types::Json as SqlJson, PgPool, Row};

fn layout_from_row(row: &PgRow) -> Result<LayoutView, sqlx::Error> {
    let layout: SqlJson<Layout> = row.try_get("layout")?;
    let style: SqlJson<Style> = row.try_get("style")?;
    let screen_w: i32 = row.try_get("screen_w")?;
    let screen_h: i32 = row.try_get("screen_h")?;
    Ok(LayoutView {
        name: row.try_get("name")?,
        screen_w,
        screen_h,
        problems: layout.0.validate(screen_w, screen_h, &style.0.hidden),
        layout: layout.0,
        style: style.0,
        updated_at: row.try_get("updated_at")?,
    })
}

pub async fn list(pool: &PgPool) -> Result<Vec<LayoutSummary>, sqlx::Error> {
    let rows = sqlx::query(
        "select name, screen_w, screen_h, layout, style, updated_at from layouts order by name asc",
    )
    .fetch_all(pool)
    .await?;
    rows.iter()
        .map(|row| {
            let layout: SqlJson<Layout> = row.try_get("layout")?;
            Ok(LayoutSummary {
                name: row.try_get("name")?,
                screen_w: row.try_get("screen_w")?,
                screen_h: row.try_get("screen_h")?,
                windows: layout.0 .0.len(),
                updated_at: row.try_get("updated_at")?,
            })
        })
        .collect()
}

pub async fn find(pool: &PgPool, name: &str) -> Result<Option<LayoutView>, sqlx::Error> {
    sqlx::query(
        "select name, screen_w, screen_h, layout, style, updated_at from layouts where name = $1",
    )
    .bind(name)
    .fetch_optional(pool)
    .await?
    .as_ref()
    .map(layout_from_row)
    .transpose()
}

pub async fn upsert(
    pool: &PgPool,
    name: &str,
    body: &LayoutBody,
) -> Result<LayoutView, sqlx::Error> {
    let row = sqlx::query(
        "insert into layouts (name, screen_w, screen_h, layout, style) values ($1, $2, $3, $4, $5) \
         on conflict (name) do update set screen_w = excluded.screen_w, \
             screen_h = excluded.screen_h, layout = excluded.layout, style = excluded.style, \
             updated_at = now() \
         returning name, screen_w, screen_h, layout, style, updated_at",
    )
    .bind(name)
    .bind(body.screen_w)
    .bind(body.screen_h)
    .bind(SqlJson(&body.layout))
    .bind(SqlJson(&body.style))
    .fetch_one(pool)
    .await?;
    layout_from_row(&row)
}

/// Whether there was one.
pub async fn delete(pool: &PgPool, name: &str) -> Result<bool, sqlx::Error> {
    sqlx::query("delete from layouts where name = $1")
        .bind(name)
        .execute(pool)
        .await
        .map(|done| done.rows_affected() > 0)
}
