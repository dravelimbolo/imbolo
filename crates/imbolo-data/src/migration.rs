//! Migrations d'un module, suivies dans une table qui lui est propre.

use std::pin::Pin;

use sea_orm::sea_query::{Alias, IntoIden};
use sea_orm::{DatabaseConnection, DbErr, DynIden};
use sea_orm_migration::{MigrationStatus, MigrationTrait, MigratorTraitSelf};

use crate::events::EventMigrator;
use crate::tasks::TaskMigrator;
use crate::{DataError, Kind};

pub use sea_orm_migration::{prelude, schema};

pub mod cli;

/// Liste ordonnée des migrations d'un module.
pub type Migrations = Vec<Box<dyn MigrationTrait>>;

/// Résultat de l'ajout des exemples : `false` si le module contient déjà des données.
pub type Demo = Pin<Box<dyn Future<Output = imbolo_runtime::Result<bool>> + Send>>;

/// Résultat d'une commande d'un module : la phrase à afficher.
pub type Answer = Pin<Box<dyn Future<Output = imbolo_runtime::Result<String>> + Send>>;

/// Commande d'un module : son nom et la fonction qui reçoit la base et les arguments.
#[derive(Debug, Clone, Copy)]
struct Command {
    name: &'static str,
    run: fn(DatabaseConnection, Vec<String>) -> Answer,
}

/// État d'une migration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Status {
    /// Nom du fichier de migration.
    pub name: String,
    /// Vrai si elle est déjà appliquée.
    pub applied: bool,
}

/// Où un module garde ses données.
#[derive(Debug, Clone, Copy)]
enum Source {
    Tables(Kind, fn() -> Migrations),
    #[cfg(feature = "mongodb")]
    Documents(fn() -> crate::mongo::Migrations),
}

/// Applique et annule les migrations d'un module.
///
/// Deux modules peuvent partager une base : chacun garde sa table de suivi.
#[derive(Debug, Clone)]
pub struct Migrator {
    module: String,
    source: Source,
    has_events: bool,
    has_tasks: bool,
    demo: Option<fn(DatabaseConnection) -> Demo>,
    command: Option<Command>,
}

impl Migrator {
    /// Prépare les migrations d'un module.
    #[must_use]
    pub fn new(module: &str, kind: Kind, migrations: fn() -> Migrations) -> Self {
        Self::from_source(module, Source::Tables(kind, migrations))
    }

    /// Prépare les migrations d'un module dont les données sont dans MongoDB.
    #[cfg(feature = "mongodb")]
    #[must_use]
    pub fn documents(module: &str, migrations: fn() -> crate::mongo::Migrations) -> Self {
        Self::from_source(module, Source::Documents(migrations))
    }

    fn from_source(module: &str, source: Source) -> Self {
        Self {
            module: module.to_owned(),
            source,
            has_events: false,
            has_tasks: false,
            demo: None,
            command: None,
        }
    }

    /// Ajoute les tables des événements, suivies à part de celles du module.
    #[must_use]
    pub fn with_events(mut self) -> Self {
        self.has_events = true;
        self
    }

    /// Ajoute les tables des tâches, suivies à part de celles du module.
    #[must_use]
    pub fn with_tasks(mut self) -> Self {
        self.has_tasks = true;
        self
    }

    /// Donne la fonction qui ajoute les exemples du module, appelée seulement par `fw demo`.
    #[must_use]
    pub fn with_demo(mut self, demo: fn(DatabaseConnection) -> Demo) -> Self {
        self.demo = Some(demo);
        self
    }

    /// Donne une commande du module, comme `fw superuser` pour les comptes.
    #[must_use]
    pub fn with_command(
        mut self,
        name: &'static str,
        run: fn(DatabaseConnection, Vec<String>) -> Answer,
    ) -> Self {
        self.command = Some(Command { name, run });
        self
    }

    pub(crate) fn module(&self) -> &str {
        &self.module
    }

    /// Base SQL du module.
    pub(crate) fn kind(&self) -> Result<Kind, DataError> {
        match self.source {
            Source::Tables(kind, _) => Ok(kind),
            #[cfg(feature = "mongodb")]
            Source::Documents(_) => Err(DataError::WrongKind(crate::url_variable(&self.module))),
        }
    }

    /// Applique toutes les migrations en attente et rend leur nombre.
    ///
    /// # Errors
    ///
    /// Renvoie l'erreur de la première migration en échec.
    pub async fn apply(&self, database: &DatabaseConnection) -> Result<usize, DbErr> {
        let mut applied = up(self, database).await?;
        if self.has_events {
            applied += up(&EventMigrator, database).await?;
        }
        if self.has_tasks {
            applied += up(&TaskMigrator, database).await?;
        }
        Ok(applied)
    }

    /// Annule les dernières migrations appliquées.
    ///
    /// # Errors
    ///
    /// Renvoie l'erreur de la première annulation en échec.
    pub async fn revert(&self, database: &DatabaseConnection, steps: u32) -> Result<(), DbErr> {
        self.down(database, Some(steps)).await
    }

    /// Lit l'état des migrations sans rien créer dans la base.
    ///
    /// # Errors
    ///
    /// Renvoie une erreur si la base est illisible.
    pub async fn status(&self, database: &DatabaseConnection) -> Result<Vec<Status>, DbErr> {
        let mut list = status(self, database).await?;
        if self.has_events {
            list.extend(status(&EventMigrator, database).await?);
        }
        if self.has_tasks {
            list.extend(status(&TaskMigrator, database).await?);
        }
        Ok(list)
    }
}

async fn status(
    migrator: &impl MigratorTraitSelf,
    database: &DatabaseConnection,
) -> Result<Vec<Status>, DbErr> {
    let list = migrator
        .get_migration_with_status_read_only(database)
        .await?;
    let list = list.iter().map(|migration| Status {
        name: migration.name().to_owned(),
        applied: migration.status() == MigrationStatus::Applied,
    });
    Ok(list.collect())
}

async fn up(
    migrator: &impl MigratorTraitSelf,
    database: &DatabaseConnection,
) -> Result<usize, DbErr> {
    let pending = status(migrator, database).await?;
    let pending = pending.iter().filter(|status| !status.applied).count();
    if pending > 0 {
        migrator.up(database, None).await?;
    }
    Ok(pending)
}

impl MigratorTraitSelf for Migrator {
    fn migrations(&self) -> Migrations {
        match self.source {
            Source::Tables(_, migrations) => migrations(),
            #[cfg(feature = "mongodb")]
            Source::Documents(_) => Vec::new(),
        }
    }

    fn migration_table_name(&self) -> DynIden {
        Alias::new(format!("fw_migrations_{}", self.module)).into_iden()
    }
}
