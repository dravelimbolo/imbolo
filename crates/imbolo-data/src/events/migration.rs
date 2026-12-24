//! Tables des événements, communes aux modules d'une même base.

use sea_orm::sea_query::{Alias, Index, IntoIden, Table};
use sea_orm::{DbErr, DynIden};
use sea_orm_migration::prelude::{MigrationName, SchemaManager};
use sea_orm_migration::{MigrationTrait, MigratorTraitSelf, schema};

use crate::migration::Migrations;

/// Migrations suivies à part : revenir à une version sans événements ne bloque pas celles du module.
pub(crate) struct EventMigrator;

impl MigratorTraitSelf for EventMigrator {
    fn migrations(&self) -> Migrations {
        vec![Box::new(CreateTables)]
    }

    fn migration_table_name(&self) -> DynIden {
        Alias::new("fw_event_migrations").into_iden()
    }
}

struct CreateTables;

impl MigrationName for CreateTables {
    fn name(&self) -> &'static str {
        "m0001_creer_evenements"
    }
}

// Répétable : deux processus d'une même base peuvent démarrer ensemble.
#[async_trait::async_trait]
impl MigrationTrait for CreateTables {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let mut outbox = Table::create();
        outbox
            .table(Alias::new("fw_outbox"))
            .if_not_exists()
            .col(schema::big_pk_auto("id"))
            .col(schema::string_len("module", 64))
            .col(schema::string_len("subscriber", 64))
            .col(schema::string_len("event_id", 36))
            .col(schema::string_len("name", 190))
            .col(schema::text("payload"))
            .col(schema::integer("attempts"))
            .col(schema::integer("refusals"))
            .col(schema::big_integer("next_attempt"))
            .col(schema::boolean("failed"));
        manager.create_table(outbox).await?;
        let mut inbox = Table::create();
        inbox
            .table(Alias::new("fw_inbox"))
            .if_not_exists()
            .col(schema::string_len("subscriber", 64))
            .col(schema::string_len("event_id", 36))
            .col(schema::big_integer("received_at"))
            .primary_key(
                Index::create()
                    .col(Alias::new("subscriber"))
                    .col(Alias::new("event_id")),
            );
        manager.create_table(inbox).await
    }
}
