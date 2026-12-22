use sqlx::PgPool;

/// One png per id.
pub async fn upsert(pool: &PgPool, ids: &[i32], pngs: &[Vec<u8>]) -> Result<(), sqlx::Error> {
    sqlx::query(
        "insert into item_icons (icon, png) \
         select * from unnest($1::int[], $2::bytea[]) \
         on conflict (icon) do update set png = excluded.png, updated_at = now()",
    )
    .bind(ids)
    .bind(pngs)
    .execute(pool)
    .await
    .map(drop)
}

pub async fn find(pool: &PgPool, icon: i32) -> Result<Option<Vec<u8>>, sqlx::Error> {
    sqlx::query_scalar("select png from item_icons where icon = $1")
        .bind(icon)
        .fetch_optional(pool)
        .await
}
