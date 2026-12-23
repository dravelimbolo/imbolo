//! Éléments liés à une ressource du même module.
//!
//! Les noms d'une page entière se lisent en une requête par lien, jamais une par ligne.

use std::collections::HashMap;

use fw_runtime::Result;
use fw_runtime::input::Choice;
use sea_orm::{ColumnTrait, DatabaseConnection, EntityTrait, QueryFilter, QueryOrder, QuerySelect};

use crate::error;

/// Nombre maximal d'éléments proposés dans une liste de choix.
pub const MAXIMUM_CHOICES: u64 = 500;

/// Noms des éléments qui portent ces identifiants. Un élément absent n'y figure pas.
///
/// # Errors
///
/// Renvoie une erreur si la base est injoignable.
pub async fn names<E: EntityTrait>(
    database: &DatabaseConnection,
    id: E::Column,
    mut ids: Vec<i64>,
    name: fn(E::Model) -> (i64, String),
) -> Result<HashMap<i64, String>> {
    ids.sort_unstable();
    ids.dedup();
    if ids.is_empty() {
        return Ok(HashMap::new());
    }
    let rows = E::find().filter(id.is_in(ids)).all(database).await;
    let rows = rows.map_err(|cause| error(&cause))?;
    Ok(rows.into_iter().map(name).collect())
}

/// Nom d'un seul élément, ou `None` s'il n'existe pas.
///
/// # Errors
///
/// Renvoie une erreur si la base est injoignable.
pub async fn name<E: EntityTrait>(
    database: &DatabaseConnection,
    id: E::Column,
    wanted: Option<i64>,
    name: fn(E::Model) -> (i64, String),
) -> Result<Option<String>> {
    let found = names::<E>(database, id, wanted.into_iter().collect(), name).await?;
    Ok(found.into_values().next())
}

/// Éléments à proposer, dans l'ordre de `order`.
///
/// L'élément `current` y figure toujours : enregistrer un formulaire ne change pas un lien que
/// la personne n'a pas touché.
///
/// # Errors
///
/// Renvoie une erreur si la base est injoignable.
pub async fn choices<E: EntityTrait>(
    database: &DatabaseConnection,
    [id, order]: [E::Column; 2],
    current: Option<i64>,
    name: fn(E::Model) -> (i64, String),
) -> Result<Vec<Choice>> {
    let query = E::find().order_by_asc(order).order_by_asc(id);
    let rows = query.limit(MAXIMUM_CHOICES).all(database).await;
    let rows = rows.map_err(|cause| error(&cause))?;
    let mut found: Vec<_> = rows.into_iter().map(name).collect();
    let missing = current.filter(|current| found.iter().all(|(id, _)| id != current));
    found.extend(names::<E>(database, id, missing.into_iter().collect(), name).await?);
    let choices = found.into_iter().map(|(id, label)| Choice { id, label });
    Ok(choices.collect())
}
