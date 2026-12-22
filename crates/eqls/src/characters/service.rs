use super::{
    data::{CharacterSummary, CharacterView, LoadoutQuery},
    resource,
};
use crate::error::AppError;
use sqlx::PgPool;

pub async fn list(pool: &PgPool) -> Result<Vec<CharacterSummary>, AppError> {
    Ok(resource::list(pool).await?)
}

pub async fn get(pool: &PgPool, server: &str, name: &str) -> Result<CharacterView, AppError> {
    let (id, mut character) = resource::find(pool, server, name)
        .await?
        .ok_or(AppError::NotFound)?;
    character.loadouts = resource::loadouts_of(pool, id).await?;
    Ok(character)
}

pub fn check_identity(character: &str, server: &str) -> Result<(), AppError> {
    if character.trim().is_empty() || server.trim().is_empty() {
        return Err(AppError::EmptyIdentity);
    }
    Ok(())
}

/// Class order is however it was written, so identity is the sorted set.
pub fn loadout_key(raw: &str) -> Option<String> {
    let mut classes: Vec<String> = raw
        .split(['/', '-', ',', ' ', '+'])
        .filter(|part| !part.is_empty())
        .map(str::to_uppercase)
        .collect();
    if classes.is_empty() {
        return None;
    }
    classes.sort();
    Some(classes.join("/"))
}

impl LoadoutQuery {
    pub fn key(&self) -> Option<String> {
        self.loadout.as_deref().and_then(loadout_key)
    }
}
