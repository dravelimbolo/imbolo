//! Migrations d'un module, suivies dans une collection qui lui est propre.

use std::collections::HashSet;

use async_trait::async_trait;
use mongodb::bson::{Bson, DateTime, Document, doc};
use mongodb::error::{Error, ErrorKind, Result};
use mongodb::options::IndexOptions;
use mongodb::{Collection, Database, IndexModel};
use sea_orm::DbErr;

use super::items::COUNTERS;
use super::{UNIQUE, duplicate, failure};
use crate::migration::Status;

const ALREADY_CREATED: i32 = 48;

/// Liste ordonnée des migrations d'un module.
pub type Migrations = Vec<Box<dyn Migration>>;

/// Changement des collections d'un module.
///
/// Il doit pouvoir recommencer sans dommage : deux applications peuvent démarrer ensemble.
#[async_trait]
pub trait Migration: Send + Sync {
    /// Nom unique, qui commence par la date.
    fn name(&self) -> &'static str;
    /// Applique le changement.
    async fn up(&self, database: &Database) -> Result<()>;
    /// L'annule.
    async fn down(&self, database: &Database) -> Result<()>;
}

/// Index d'un champ.
#[derive(Debug, Clone, Copy)]
pub struct Index {
    field: &'static str,
    is_unique: bool,
}

impl Index {
    /// Accélère la recherche d'une valeur exacte.
    #[must_use]
    pub const fn plain(field: &'static str) -> Self {
        Self {
            field,
            is_unique: false,
        }
    }

    /// Refuse deux éléments avec la même valeur. Plusieurs peuvent ne pas en avoir.
    #[must_use]
    pub const fn unique(field: &'static str) -> Self {
        Self {
            field,
            is_unique: true,
        }
    }

    fn model(self) -> IndexModel {
        let start = if self.is_unique { UNIQUE } else { "index_" };
        let options = IndexOptions::builder()
            .name(format!("{start}{}", self.field))
            .unique(self.is_unique)
            .sparse(self.is_unique)
            .build();
        IndexModel::builder()
            .keys(doc! { self.field: 1 })
            .options(options)
            .build()
    }
}

/// Crée une collection et ses index, si elle n'existe pas encore.
///
/// # Errors
///
/// Renvoie une erreur si la base refuse la création.
pub async fn create(database: &Database, name: &str, indexes: &[Index]) -> Result<()> {
    match database.create_collection(name).await {
        Err(error) if is_command(&error, ALREADY_CREATED) => {}
        result => result?,
    }
    let models: Vec<_> = indexes.iter().map(|index| index.model()).collect();
    if !models.is_empty() {
        let items: Collection<Document> = database.collection(name);
        items.create_indexes(models).await?;
    }
    Ok(())
}

/// Supprime une collection et oublie son dernier identifiant.
///
/// # Errors
///
/// Renvoie une erreur si la base refuse la suppression.
pub async fn drop(database: &Database, name: &str) -> Result<()> {
    database.collection::<Document>(name).drop().await?;
    let counters: Collection<Document> = database.collection(COUNTERS);
    counters.delete_one(doc! { "_id": name }).await?;
    Ok(())
}

fn is_command(error: &Error, code: i32) -> bool {
    matches!(error.kind.as_ref(), ErrorKind::Command(error) if error.code == code)
}

fn journal(database: &Database, module: &str) -> Collection<Document> {
    database.collection(&format!("fw_migrations_{module}"))
}

/// Lit l'état des migrations sans rien créer dans la base.
///
/// # Errors
///
/// Renvoie une erreur si la base est illisible.
pub async fn status(
    database: &Database,
    module: &str,
    list: &Migrations,
) -> std::result::Result<Vec<Status>, DbErr> {
    let applied = applied(database, module).await.map_err(|e| failure(&e))?;
    let list = list.iter().map(|migration| Status {
        name: migration.name().to_owned(),
        applied: applied.contains(migration.name()),
    });
    Ok(list.collect())
}

async fn applied(database: &Database, module: &str) -> Result<HashSet<String>> {
    let names = journal(database, module).distinct("_id", doc! {}).await?;
    let names = names.into_iter().filter_map(|name| match name {
        Bson::String(name) => Some(name),
        _ => None,
    });
    Ok(names.collect())
}

/// Applique les migrations en attente et rend leur nombre.
///
/// # Errors
///
/// Renvoie l'erreur de la première migration en échec.
pub async fn apply(
    database: &Database,
    module: &str,
    list: &Migrations,
) -> std::result::Result<usize, DbErr> {
    let run = async {
        let applied = applied(database, module).await?;
        let pending = list
            .iter()
            .filter(|migration| !applied.contains(migration.name()));
        let mut count = 0;
        for migration in pending {
            migration.up(database).await?;
            let line = doc! { "_id": migration.name(), "at": DateTime::now() };
            match journal(database, module).insert_one(line).await {
                // Une autre application vient de faire le même travail.
                Err(error) if duplicate(&error).is_some() => {}
                result => {
                    result?;
                    count += 1;
                }
            }
        }
        Ok(count)
    };
    run.await.map_err(|e| failure(&e))
}

/// Annule les dernières migrations appliquées.
///
/// # Errors
///
/// Renvoie l'erreur de la première annulation en échec.
pub async fn revert(
    database: &Database,
    module: &str,
    list: &Migrations,
    steps: u32,
) -> std::result::Result<(), DbErr> {
    let run = async {
        let applied = applied(database, module).await?;
        let done = list
            .iter()
            .rev()
            .filter(|migration| applied.contains(migration.name()));
        for migration in done.take(usize::try_from(steps).unwrap_or(usize::MAX)) {
            migration.down(database).await?;
            let line = doc! { "_id": migration.name() };
            journal(database, module).delete_one(line).await?;
        }
        Ok(())
    };
    run.await.map_err(|e| failure(&e))
}
