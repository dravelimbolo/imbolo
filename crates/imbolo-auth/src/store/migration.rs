//! Création des tables.

use async_trait::async_trait;
use imbolo_data::migration::{Migrations, prelude::*, schema};
use imbolo_data::sea_orm::DbErr;

const ACCOUNTS: &str = "auth_accounts";
const ROLES: &str = "auth_roles";
const SESSIONS: &str = "auth_sessions";
const SECOND_FACTORS: &str = "auth_second_factors";
const RECOVERY_CODES: &str = "auth_recovery_codes";
const EXTERNAL_IDENTITIES: &str = "auth_external_identities";
const EXTERNAL_FLOWS: &str = "auth_external_flows";
const INVITATIONS: &str = "auth_invitations";
const GROUPS: &str = "auth_groups";
const GROUP_PERMISSIONS: &str = "auth_group_permissions";
const ACCOUNT_PERMISSIONS: &str = "auth_account_permissions";
const JOURNAL: &str = "auth_journal";

/// Migrations des comptes, dans leur ordre d'application.
#[must_use]
pub fn migrations() -> Migrations {
    vec![
        Box::new(CreateTables),
        Box::new(CreateSecondFactors),
        Box::new(CreateExternalIdentities),
        Box::new(CreateInvitations),
        Box::new(AddPreferences),
        Box::new(CreateGroups),
        Box::new(CreateJournal),
    ]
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
        drop_tables(manager, &[SESSIONS, ROLES, ACCOUNTS]).await
    }
}

async fn drop_tables(manager: &SchemaManager<'_>, tables: &[&str]) -> Result<(), DbErr> {
    for table in tables {
        let mut drop = Table::drop();
        manager
            .drop_table(drop.table(Alias::new(*table)).to_owned())
            .await?;
    }
    Ok(())
}

struct CreateSecondFactors;

impl MigrationName for CreateSecondFactors {
    fn name(&self) -> &'static str {
        "m20261223_000002_ajouter_la_double_authentification"
    }
}

#[async_trait]
impl MigrationTrait for CreateSecondFactors {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let mut factors = Table::create();
        factors
            .table(Alias::new(SECOND_FACTORS))
            .col(schema::big_integer("account_id").primary_key())
            .col(schema::string_len("secret", 64))
            .col(schema::boolean("active"))
            .col(schema::big_integer("last_step"))
            .foreign_key(&mut owned_by_account(SECOND_FACTORS));
        manager.create_table(factors).await?;

        let mut codes = Table::create();
        codes
            .table(Alias::new(RECOVERY_CODES))
            .col(schema::big_integer("account_id"))
            .col(schema::string_len("digest", 64))
            .primary_key(
                Index::create()
                    .col(Alias::new("account_id"))
                    .col(Alias::new("digest")),
            )
            .foreign_key(&mut owned_by_account(RECOVERY_CODES));
        manager.create_table(codes).await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        drop_tables(manager, &[RECOVERY_CODES, SECOND_FACTORS]).await
    }
}

struct CreateExternalIdentities;

impl MigrationName for CreateExternalIdentities {
    fn name(&self) -> &'static str {
        "m20261223_000003_ajouter_les_connexions_externes"
    }
}

#[async_trait]
impl MigrationTrait for CreateExternalIdentities {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let mut identities = Table::create();
        identities
            .table(Alias::new(EXTERNAL_IDENTITIES))
            .col(schema::string_len("provider", 40))
            .col(schema::string_len("subject", 64))
            .col(schema::big_integer("account_id"))
            .primary_key(
                Index::create()
                    .col(Alias::new("provider"))
                    .col(Alias::new("subject")),
            )
            .foreign_key(&mut owned_by_account(EXTERNAL_IDENTITIES));
        manager.create_table(identities).await?;

        let mut flows = Table::create();
        flows
            .table(Alias::new(EXTERNAL_FLOWS))
            .col(schema::string_len("digest", 64).primary_key())
            .col(schema::string_len("provider", 40))
            .col(schema::string_len("nonce", 64))
            .col(schema::string_len("verifier", 64))
            .col(schema::big_integer_null("account_id"))
            .col(schema::big_integer("expires_at"))
            .foreign_key(&mut owned_by_account(EXTERNAL_FLOWS));
        manager.create_table(flows).await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        drop_tables(manager, &[EXTERNAL_FLOWS, EXTERNAL_IDENTITIES]).await
    }
}

struct CreateInvitations;

impl MigrationName for CreateInvitations {
    fn name(&self) -> &'static str {
        "m20261223_000004_ajouter_les_liens_par_message"
    }
}

/// Le compte peut ne pas exister encore : la table ne désigne donc qu'une adresse.
#[async_trait]
impl MigrationTrait for CreateInvitations {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let mut invitations = Table::create();
        invitations
            .table(Alias::new(INVITATIONS))
            .col(schema::string_len("digest", 64).primary_key())
            .col(schema::string_len("email", 254))
            .col(schema::big_integer("expires_at"));
        manager.create_table(invitations).await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        drop_tables(manager, &[INVITATIONS]).await
    }
}

struct AddPreferences;

impl MigrationName for AddPreferences {
    fn name(&self) -> &'static str {
        "m20261223_000005_ajouter_les_preferences"
    }
}

const PREFERENCES: [(&str, u32); 2] = [("language", 20), ("zone", 64)];

/// SQLite n'accepte qu'un changement de colonne par instruction.
#[async_trait]
impl MigrationTrait for AddPreferences {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        for (name, length) in PREFERENCES {
            let mut change = Table::alter();
            change
                .table(Alias::new(ACCOUNTS))
                .add_column(schema::string_len_null(name, length));
            manager.alter_table(change).await?;
        }
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        for (name, _) in PREFERENCES {
            let mut change = Table::alter();
            change
                .table(Alias::new(ACCOUNTS))
                .drop_column(Alias::new(name));
            manager.alter_table(change).await?;
        }
        Ok(())
    }
}

struct CreateGroups;

impl MigrationName for CreateGroups {
    fn name(&self) -> &'static str {
        "m20261225_000006_ajouter_les_groupes_et_les_droits"
    }
}

/// Les membres d'un groupe sont dans la table des rôles, qui portent le même nom.
#[async_trait]
impl MigrationTrait for CreateGroups {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let mut groups = Table::create();
        groups
            .table(Alias::new(GROUPS))
            .col(schema::string_len("name", 40).primary_key())
            .col(schema::big_integer("created_at"));
        manager.create_table(groups).await?;

        let mut owned_by_group = ForeignKey::create();
        owned_by_group
            .name(format!("fk_{GROUP_PERMISSIONS}_group"))
            .from(Alias::new(GROUP_PERMISSIONS), Alias::new("group_name"))
            .to(Alias::new(GROUPS), Alias::new("name"))
            .on_delete(ForeignKeyAction::Cascade);
        let mut of_groups = Table::create();
        of_groups
            .table(Alias::new(GROUP_PERMISSIONS))
            .col(schema::string_len("group_name", 40))
            .col(schema::string_len("permission", 190))
            .primary_key(
                Index::create()
                    .col(Alias::new("group_name"))
                    .col(Alias::new("permission")),
            )
            .foreign_key(&mut owned_by_group);
        manager.create_table(of_groups).await?;

        let mut of_accounts = Table::create();
        of_accounts
            .table(Alias::new(ACCOUNT_PERMISSIONS))
            .col(schema::big_integer("account_id"))
            .col(schema::string_len("permission", 190))
            .primary_key(
                Index::create()
                    .col(Alias::new("account_id"))
                    .col(Alias::new("permission")),
            )
            .foreign_key(&mut owned_by_account(ACCOUNT_PERMISSIONS));
        manager.create_table(of_accounts).await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        drop_tables(manager, &[ACCOUNT_PERMISSIONS, GROUP_PERMISSIONS, GROUPS]).await
    }
}

struct CreateJournal;

impl MigrationName for CreateJournal {
    fn name(&self) -> &'static str {
        "m20261226_000007_ajouter_le_journal"
    }
}

/// Supprimer un compte garde ses actions : aucune clé étrangère ne le désigne.
#[async_trait]
impl MigrationTrait for CreateJournal {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let mut journal = Table::create();
        journal
            .table(Alias::new(JOURNAL))
            .col(schema::big_pk_auto("id"))
            .col(schema::big_integer("at"))
            .col(schema::big_integer("account_id"))
            .col(schema::string_len("email", 254))
            .col(schema::string_len("action", 20))
            .col(schema::string_len("resource", 190))
            .col(schema::string_len("element", 190))
            .col(schema::string_len("title", 190))
            .col(schema::string_len("fields", 2000));
        manager.create_table(journal).await?;
        for (name, columns) in JOURNAL_INDEXES {
            let mut index = Index::create();
            index.name(name).table(Alias::new(JOURNAL));
            for column in columns {
                index.col(Alias::new(*column));
            }
            manager.create_index(index).await?;
        }
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        drop_tables(manager, &[JOURNAL]).await
    }
}

/// Historique d'un élément, dernières actions d'une personne, puis oubli des plus anciennes.
const JOURNAL_INDEXES: [(&str, &[&str]); 3] = [
    ("idx_auth_journal_element", &["resource", "element"]),
    ("idx_auth_journal_account_id", &["account_id"]),
    ("idx_auth_journal_at", &["at"]),
];
