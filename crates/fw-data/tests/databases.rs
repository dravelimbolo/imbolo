//! Mêmes migrations et mêmes requêtes sur chaque base prise en charge.
//!
//! SQLite est toujours testé. PostgreSQL et MySQL le sont si leur adresse est
//! fournie ; `FW_TEST_ALL_DATABASES` rend cette adresse obligatoire.

#![allow(clippy::unwrap_used)]

use fw_data::Kind;
use fw_data::migration::{Migrations, Migrator, prelude::*, schema};
use fw_data::sea_orm::{
    ActiveModelTrait, ActiveValue::Set, Database, DatabaseConnection, EntityTrait,
};
use fw_runtime::ErrorKind;

mod product {
    use fw_data::sea_orm::{self, entity::prelude::*};

    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
    #[sea_orm(table_name = "essai_produits")]
    pub struct Model {
        #[sea_orm(primary_key)]
        pub id: i64,
        #[sea_orm(unique)]
        pub nom: String,
        pub prix: Option<i64>,
        pub actif: bool,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

struct Create;

impl MigrationName for Create {
    fn name(&self) -> &'static str {
        "m0001_creer_produits"
    }
}

#[async_trait::async_trait]
impl MigrationTrait for Create {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let mut table = Table::create();
        table
            .table(Alias::new("essai_produits"))
            .col(schema::big_pk_auto("id"))
            .col(schema::string_uniq("nom"))
            .col(schema::big_integer_null("prix"))
            .col(schema::boolean("actif"));
        manager.create_table(table).await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let mut table = Table::drop();
        manager
            .drop_table(table.table(Alias::new("essai_produits")).to_owned())
            .await
    }
}

fn migrations() -> Migrations {
    vec![Box::new(Create)]
}

fn nothing() -> Migrations {
    Vec::new()
}

async fn scenario(database: &DatabaseConnection) {
    let migrator = Migrator::new("essai", Kind::Sqlite, migrations);
    let applied = async || migrator.status(database).await.unwrap()[0].applied;
    assert!(!applied().await);
    assert_eq!(migrator.apply(database).await.unwrap(), 1);
    assert_eq!(migrator.apply(database).await.unwrap(), 0);
    assert!(applied().await);

    // Un autre module sur la même base ne voit pas ces migrations.
    let other = Migrator::new("autre", Kind::Sqlite, nothing);
    assert_eq!(other.apply(database).await.unwrap(), 0);

    queries(database).await;

    removal(&migrator, database).await;
}

async fn removal(migrator: &Migrator, database: &DatabaseConnection) {
    migrator.revert(database, 1).await.unwrap();
    assert!(!migrator.status(database).await.unwrap()[0].applied);
    let missing = product::Entity::find().one(database).await.unwrap_err();
    let public = fw_data::error(&missing);
    assert_eq!(public.kind, ErrorKind::Unavailable);
    assert!(!public.message.contains("essai_produits"));
}

async fn queries(database: &DatabaseConnection) {
    let row = |name: &str| product::ActiveModel {
        nom: Set(name.to_owned()),
        prix: Set(None),
        actif: Set(true),
        ..Default::default()
    };
    let saved = row("Été").insert(database).await.unwrap();
    let found = product::Entity::find_by_id(saved.id)
        .one(database)
        .await
        .unwrap();
    assert_eq!(found, Some(saved));
    let duplicate = row("Été").insert(database).await.unwrap_err();
    assert_eq!(fw_data::error(&duplicate).kind, ErrorKind::Conflict);
}

async fn server(variable: &str) {
    let Ok(url) = std::env::var(variable) else {
        assert!(
            std::env::var_os("FW_TEST_ALL_DATABASES").is_none(),
            "{variable} est obligatoire"
        );
        eprintln!("ignoré : {variable} absente");
        return;
    };
    scenario(&Database::connect(url).await.unwrap()).await;
}

#[tokio::test]
async fn sqlite() {
    let directory = tempfile::tempdir().unwrap();
    let url = format!(
        "sqlite://{}?mode=rwc",
        directory.path().join("essai.sqlite").display()
    );
    scenario(&Database::connect(url).await.unwrap()).await;
}

#[tokio::test]
async fn postgres() {
    server("FW_TEST_POSTGRES_URL").await;
}

#[tokio::test]
async fn mysql() {
    server("FW_TEST_MYSQL_URL").await;
}
