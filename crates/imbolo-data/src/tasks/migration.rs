//! Tables des tâches, communes aux modules d'une même base.

use sea_orm::sea_query::{Alias, IntoIden, Table};
use sea_orm::{DbErr, DynIden};
use sea_orm_migration::prelude::{MigrationName, SchemaManager};
use sea_orm_migration::{MigrationTrait, MigratorTraitSelf, schema};

use crate::migration::Migrations;

/// Migrations suivies à part, comme celles des événements.
pub(crate) struct TaskMigrator;

impl MigratorTraitSelf for TaskMigrator {
    fn migrations(&self) -> Migrations {
        vec![Box::new(CreateTables)]
    }

    fn migration_table_name(&self) -> DynIden {
        Alias::new("fw_task_migrations").into_iden()
    }
}

struct CreateTables;

impl MigrationName for CreateTables {
    fn name(&self) -> &'static str {
        "m0001_creer_taches"
    }
}

// Répétable : deux processus d'une même base peuvent démarrer ensemble.
#[async_trait::async_trait]
impl MigrationTrait for CreateTables {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let mut tasks = Table::create();
        tasks
            .table(Alias::new("fw_tasks"))
            .if_not_exists()
            .col(schema::big_pk_auto("id"))
            .col(schema::string_len("name", 190))
            .col(schema::text("payload"))
            .col(schema::boolean("planned"))
            .col(schema::integer("attempts"))
            .col(schema::integer("refusals"))
            .col(schema::big_integer("next_attempt"))
            .col(schema::boolean("failed"));
        manager.create_table(tasks).await?;
        let mut schedules = Table::create();
        schedules
            .table(Alias::new("fw_schedules"))
            .if_not_exists()
            .col(schema::string_len("name", 190).primary_key())
            .col(schema::string_len("rule", 190))
            .col(schema::big_integer("next_run"));
        manager.create_table(schedules).await
    }
}
