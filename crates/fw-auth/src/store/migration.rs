//! Création des tables.

use async_trait::async_trait;
use fw_data::migration::{Migrations, prelude::*, schema};
use fw_data::sea_orm::DbErr;

const ACCOUNTS: &str = "auth_accounts";
const ROLES: &str = "auth_roles";
const SESSIONS: &str = "auth_sessions";

/// Migrations des comptes, dans leur ordre d'application.
#[must_use]
pub fn migrations() -> Migrations {
    vec![Box::new(CreateTables)]
}

struct CreateTables;

impl MigrationName for CreateTables {
    fn name(&self) -> &'static str {
        "m20261223_000001_creer_les_comptes"
    }
}

/// Supprimer un compte supprime ses rôles et ses sessions.
fn owned_by_account(table: &str) -> ForeignKeyCreateStatement {
    let mut key = ForeignKey::create();
    key.name(format!("fk_{table}_account"))
        .from(Alias::new(table), Alias::new("account_id"))
        .to(Alias::new(ACCOUNTS), Alias::new("id"))
        .on_delete(ForeignKeyAction::Cascade);
    key
}

#[async_trait]
impl MigrationTrait for CreateTables {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let mut accounts = Table::create();
        accounts
            .table(Alias::new(ACCOUNTS))
            .col(schema::big_pk_auto("id"))
            .col(schema::string_len("email", 254).unique_key())
            .col(schema::string_len("password_hash", 255))
            .col(schema::big_integer("created_at"));
        manager.create_table(accounts).await?;

        let mut roles = Table::create();
        roles
            .table(Alias::new(ROLES))
            .col(schema::big_integer("account_id"))
            .col(schema::string_len("name", 40))
            .primary_key(
                Index::create()
                    .col(Alias::new("account_id"))
                    .col(Alias::new("name")),
            )
            .foreign_key(&mut owned_by_account(ROLES));
        manager.create_table(roles).await?;

        let mut sessions = Table::create();
        sessions
            .table(Alias::new(SESSIONS))
            .col(schema::string_len("digest", 64).primary_key())
            .col(schema::big_integer("account_id"))
            .col(schema::big_integer("expires_at"))
            .foreign_key(&mut owned_by_account(SESSIONS));
        manager.create_table(sessions).await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        for table in [SESSIONS, ROLES, ACCOUNTS] {
            let mut drop = Table::drop();
            manager
                .drop_table(drop.table(Alias::new(table)).to_owned())
                .await?;
        }
        Ok(())
    }
}
