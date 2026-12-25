//! Éléments liés à une ressource du même module.
//!
//! Les noms d'une page entière se lisent en une requête par lien, jamais une par ligne.

use std::collections::{BTreeSet, HashMap};

use imbolo_runtime::Result;
use imbolo_runtime::input::Choice;
use sea_orm::{ColumnTrait, DatabaseConnection, EntityTrait, QueryFilter, QueryOrder, QuerySelect};

use crate::error;
use crate::migration::prelude::*;

/// Nombre maximal d'éléments proposés dans une liste de choix.
pub const MAXIMUM_CHOICES: u64 = 500;

/// PostgreSQL limite le nom d'un index à 63 caractères, unique dans la base.
const MAXIMUM_INDEX_NAME: usize = 60;

/// Clé étrangère d'une colonne vers l'identifiant de `target`.
#[must_use]
pub fn key(table: &str, column: &str, target: &str) -> ForeignKeyCreateStatement {
    ForeignKey::create()
        .from(Alias::new(table), Alias::new(column))
        .to(Alias::new(target), Alias::new("id"))
        .to_owned()
}

/// Accélère la recherche des éléments liés. À appeler dans la migration qui crée la colonne.
///
/// # Errors
///
/// Renvoie une erreur si la base refuse la création.
pub async fn create_index(
    manager: &SchemaManager<'_>,
    table: &str,
    column: &str,
) -> std::result::Result<(), DbErr> {
    let name = format!("idx_{table}_{column}");
    let name = &name[name.len().saturating_sub(MAXIMUM_INDEX_NAME)..];
    let mut index = Index::create();
    index
        .name(name)
        .table(Alias::new(table))
        .col(Alias::new(column));
    manager.create_index(index).await
}

/// Ressource visée par un lien.
pub struct Target<E: EntityTrait> {
    /// Colonne de l'identifiant.
    pub id: E::Column,
    /// Colonne qui ordonne les éléments proposés.
    pub order: E::Column,
    /// Identifiant et nom affiché d'un élément.
    pub name: fn(E::Model) -> (i64, String),
}

impl<E: EntityTrait> Target<E> {
    /// Noms des éléments qui portent ces identifiants. Un élément absent n'y figure pas.
    ///
    /// # Errors
    ///
    /// Renvoie une erreur si la base est injoignable.
    pub async fn names(
        &self,
        database: &DatabaseConnection,
        ids: impl Iterator<Item = i64>,
    ) -> Result<HashMap<i64, String>> {
        let ids: BTreeSet<_> = ids.collect();
        if ids.is_empty() {
            return Ok(HashMap::new());
        }
        let rows = E::find().filter(self.id.is_in(ids)).all(database).await;
        let rows = rows.map_err(|cause| error(&cause))?;
        Ok(rows.into_iter().map(self.name).collect())
    }

    /// Nom d'un seul élément, ou `None` s'il n'existe pas.
    ///
    /// # Errors
    ///
    /// Renvoie une erreur si la base est injoignable.
    pub async fn name(
        &self,
        database: &DatabaseConnection,
        wanted: Option<i64>,
    ) -> Result<Option<String>> {
        let found = self.names(database, wanted.into_iter()).await?;
        Ok(found.into_values().next())
    }

    /// Éléments à proposer, dans l'ordre de `order`.
    ///
    /// Les éléments `current` y figurent toujours : enregistrer un formulaire ne change pas un lien
    /// que la personne n'a pas touché.
    ///
    /// # Errors
    ///
    /// Renvoie une erreur si la base est injoignable.
    pub async fn choices(
        &self,
        database: &DatabaseConnection,
        current: impl IntoIterator<Item = i64>,
    ) -> Result<Vec<Choice>> {
        let query = E::find().order_by_asc(self.order).order_by_asc(self.id);
        let rows = query.limit(MAXIMUM_CHOICES).all(database).await;
        let rows = rows.map_err(|cause| error(&cause))?;
        let mut found: Vec<_> = rows.into_iter().map(self.name).collect();
        let known: BTreeSet<_> = found.iter().map(|(id, _)| *id).collect();
        let missing = current.into_iter().filter(|id| !known.contains(id));
        found.extend(self.names(database, missing).await?);
        let choices = found.into_iter().map(|(id, label)| Choice { id, label });
        Ok(choices.collect())
    }
}
