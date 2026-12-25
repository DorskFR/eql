use sqlx::{
    migrate::{MigrateError, Migrator},
    PgPool,
};
use std::collections::BTreeSet;

static MIGRATOR: Migrator = sqlx::migrate!("./migrations");

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Migrate(#[from] MigrateError),
    #[error(transparent)]
    Database(#[from] sqlx::Error),
    #[error("a newer version migrated this database, but migration {0} is missing in it")]
    Gap(i64),
}

/// Applies the pending migrations. A database that a newer version has migrated is taken as it
/// is, so that a release can be rolled back.
pub async fn run(pool: &PgPool) -> Result<(), Error> {
    let known: BTreeSet<i64> = MIGRATOR.iter().map(|m| m.version).collect();
    check(&known, &applied(pool).await?)?;
    let mut migrator = sqlx::migrate!("./migrations");
    migrator.set_ignore_missing(true);
    migrator.run(pool).await?;
    Ok(())
}

async fn applied(pool: &PgPool) -> Result<BTreeSet<i64>, sqlx::Error> {
    let table: Option<String> = sqlx::query_scalar("select to_regclass('_sqlx_migrations')::text")
        .fetch_one(pool)
        .await?;
    if table.is_none() {
        return Ok(BTreeSet::new());
    }
    let versions: Vec<i64> = sqlx::query_scalar("select version from _sqlx_migrations")
        .fetch_all(pool)
        .await?;
    Ok(versions.into_iter().collect())
}

/// Only migrations newer than all known ones may be unknown, and next to those every known one
/// must be there: this version must not change a newer schema.
fn check(known: &BTreeSet<i64>, applied: &BTreeSet<i64>) -> Result<(), Error> {
    let newest = known.last().copied().unwrap_or(0);
    if let Some(&version) = applied.difference(known).find(|v| **v <= newest) {
        return Err(MigrateError::VersionMissing(version).into());
    }
    if applied.last().is_some_and(|v| *v > newest) {
        if let Some(&version) = known.difference(applied).next() {
            return Err(Error::Gap(version));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::TestDb;

    async fn record(pool: &PgPool, version: i64) {
        sqlx::query(
            "insert into _sqlx_migrations (version, description, success, checksum, execution_time)
             values ($1, 'of another version', true, '\\x00', 0)",
        )
        .bind(version)
        .execute(pool)
        .await
        .unwrap();
    }

    fn newest() -> i64 {
        MIGRATOR.iter().map(|m| m.version).max().unwrap()
    }

    #[tokio::test]
    async fn a_database_of_a_newer_version_is_taken_as_it_is() {
        let Some(db) = TestDb::create().await else {
            return;
        };
        record(&db.pool, newest() + 1).await;
        run(&db.pool).await.unwrap();
    }

    #[tokio::test]
    async fn a_newer_database_with_a_gap_is_refused_and_not_changed() {
        let Some(db) = TestDb::create().await else {
            return;
        };
        record(&db.pool, newest() + 1).await;
        sqlx::query("delete from _sqlx_migrations where version = $1")
            .bind(newest())
            .execute(&db.pool)
            .await
            .unwrap();
        let refused = run(&db.pool).await;
        assert!(
            matches!(refused, Err(Error::Gap(v)) if v == newest()),
            "{refused:?}"
        );
        assert!(!applied(&db.pool).await.unwrap().contains(&newest()));
    }

    #[test]
    fn an_unknown_migration_between_the_known_ones_is_refused() {
        let refused = check(&[1, 3].into(), &[1, 2, 3].into());
        assert!(matches!(
            refused,
            Err(Error::Migrate(MigrateError::VersionMissing(2)))
        ));
    }

    #[test]
    fn a_new_or_older_database_gets_the_pending_ones() {
        check(&[1, 2, 3].into(), &[].into()).unwrap();
        check(&[1, 2, 3].into(), &[1, 2].into()).unwrap();
    }
}
