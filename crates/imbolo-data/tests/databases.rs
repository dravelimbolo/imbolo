//! Mêmes migrations et mêmes requêtes sur chaque base prise en charge.
//!
//! SQLite est toujours testé. PostgreSQL et MySQL le sont si leur adresse est
//! fournie ; `FW_TEST_ALL_DATABASES` rend cette adresse obligatoire.

#![allow(clippy::unwrap_used)]

use imbolo_data::migration::{Migrations, Migrator, prelude::*, schema};
use imbolo_data::sea_orm::{
    ActiveModelTrait, ActiveValue::Set, ColumnTrait, ConnectionTrait, Database, DatabaseConnection,
    EntityTrait, QueryFilter,
};
use imbolo_data::time::InstantColumn;
use imbolo_data::{Kind, links, search};
use imbolo_runtime::ErrorKind;
use imbolo_runtime::time::{Date, Instant};

mod product {
    use imbolo_data::sea_orm::{self, entity::prelude::*};
    use imbolo_data::time::{DateColumn, InstantColumn};

    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
    #[sea_orm(table_name = "essai_produits")]
    pub struct Model {
        #[sea_orm(primary_key)]
        pub id: i64,
        #[sea_orm(unique)]
        pub nom: String,
        pub prix: Option<i64>,
        pub actif: bool,
        pub jour: Option<DateColumn>,
        pub debut: Option<InstantColumn>,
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
            .col(schema::boolean("actif"))
            .col(schema::date_null("jour"))
            .col(schema::date_time_null("debut"));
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
    choices(database).await;
    lists(database).await;

    removal(&migrator, database).await;
}

async fn removal(migrator: &Migrator, database: &DatabaseConnection) {
    migrator.revert(database, 1).await.unwrap();
    assert!(!migrator.status(database).await.unwrap()[0].applied);
    let missing = product::Entity::find().one(database).await.unwrap_err();
    let public = imbolo_data::error(&missing);
    assert_eq!(public.kind, ErrorKind::Unavailable);
    assert!(!public.message.contains("essai_produits"));
}

async fn queries(database: &DatabaseConnection) {
    let row = |name: &str| product::ActiveModel {
        nom: Set(name.to_owned()),
        prix: Set(None),
        actif: Set(true),
        jour: Set(None),
        debut: Set(None),
        ..Default::default()
    };
    let saved = row("Été").insert(database).await.unwrap();
    let found = product::Entity::find_by_id(saved.id)
        .one(database)
        .await
        .unwrap();
    assert_eq!(found, Some(saved));
    let duplicate = row("Été").insert(database).await.unwrap_err();
    assert_eq!(imbolo_data::error(&duplicate).kind, ErrorKind::Conflict);

    // Valeurs extrêmes, avant 1970, au-delà de 2038 et au passage à l'heure d'été.
    for (day, moment) in [
        ("1000-01-01", "1000-01-01T00:00:00Z"),
        ("1969-12-31", "1969-12-31T23:59:59Z"),
        ("2024-02-29", "2026-03-29T01:30:07Z"),
        ("9999-12-31", "9999-12-30T21:59:59Z"),
    ] {
        let (jour, debut): (Date, Instant) = (day.parse().unwrap(), moment.parse().unwrap());
        let mut dated = row(day);
        dated.jour = Set(Some(jour.into()));
        dated.debut = Set(Some(debut.into()));
        let id = dated.insert(database).await.unwrap().id;
        let query = product::Entity::find_by_id(id)
            .filter(product::Column::Debut.eq(InstantColumn::from(debut)));
        let found = query.one(database).await.unwrap().unwrap();
        assert_eq!(found.jour.map(Date::from), Some(jour));
        assert_eq!(found.debut.map(Instant::from), Some(debut));
    }
}

/// Au-delà de la limite, l'élément déjà lié reste proposé.
async fn choices(database: &DatabaseConnection) {
    let rows = (0..=links::MAXIMUM_CHOICES).map(|number| product::ActiveModel {
        nom: Set(format!("choix {number:04}")),
        actif: Set(true),
        ..Default::default()
    });
    let last = product::Entity::insert_many(rows).exec(database).await;
    last.unwrap();
    let query = product::Entity::find().filter(product::Column::Nom.eq("Été"));
    let linked = query.one(database).await.unwrap().unwrap().id;
    let target: links::Target<product::Entity> = links::Target {
        id: product::Column::Id,
        order: product::Column::Nom,
        name: |row| (row.id, row.nom),
    };
    let list = async |current| {
        let found = target.choices(database, current).await;
        found.unwrap()
    };
    let limit = usize::try_from(links::MAXIMUM_CHOICES).unwrap();
    assert_eq!(list(None).await.len(), limit);
    let extended = list(Some(linked)).await;
    assert_eq!(extended.len(), limit + 1);
    assert!(
        extended
            .iter()
            .any(|choice| choice.id == linked && choice.label == "Été")
    );
    assert_eq!(list(Some(i64::MAX)).await.len(), limit);
    let names = target.names(database, [linked, linked, i64::MAX].into_iter());
    assert_eq!(
        names.await.unwrap().into_iter().collect::<Vec<_>>(),
        [(linked, "Été".to_owned())]
    );
}

/// Recherche littérale, valeurs absentes à la fin et égalités départagées.
async fn lists(database: &DatabaseConnection) {
    let deleted = product::Entity::delete_many().exec(database).await;
    deleted.unwrap();
    let mut ids = Vec::new();
    for (name, price) in [
        ("Remise 50%", Some(2)),
        ("remise_50", None),
        ("REMISE 500!", Some(1)),
        (r"C:\Remise", Some(2)),
        ("L'été", None),
    ] {
        let row = product::ActiveModel {
            nom: Set(name.to_owned()),
            prix: Set(price),
            actif: Set(true),
            ..Default::default()
        };
        ids.push(row.insert(database).await.unwrap().id);
    }
    let (id, name, price) = (
        product::Column::Id,
        product::Column::Nom,
        product::Column::Prix,
    );
    let cases: [(&str, _, &[usize]); 13] = [
        ("  ", None, &[0, 1, 2, 3, 4]),
        ("Remise", None, &[0, 1, 2, 3]),
        ("0%", None, &[0]),
        ("e_5", None, &[1]),
        ("0!", None, &[2]),
        (r":\r", None, &[3]),
        ("l'été", None, &[4]),
        ("absent", None, &[]),
        ("", Some((price, false)), &[2, 0, 3, 1, 4]),
        ("", Some((price, true)), &[0, 3, 2, 1, 4]),
        ("", Some((id, true)), &[4, 3, 2, 1, 0]),
        // Une majuscule ne passe pas avant une minuscule.
        ("5", Some((name, true)), &[1, 2, 0]),
        ("'", Some((name, false)), &[4]),
    ];
    for (text, order, expected) in cases {
        let query = search::containing(product::Entity::find(), text, [name]);
        let rows = search::sorted(query, order, id).all(database).await;
        // Position dans la liste ci-dessus : les identifiants changent selon la base.
        let rows = rows.unwrap().into_iter();
        let found: Vec<_> = rows
            .map(|row| ids.iter().position(|id| *id == row.id).unwrap())
            .collect();
        assert_eq!(found, expected, "{text} {order:?}");
    }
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

/// MySQL garde en mémoire un compte déjà connecté : seul un compte neuf montre que la connexion
/// est chiffrée, car il envoie son mot de passe.
#[tokio::test]
async fn mysql_accepte_un_compte_neuf() {
    let Ok(url) = std::env::var("FW_TEST_MYSQL_URL") else {
        assert!(std::env::var_os("FW_TEST_ALL_DATABASES").is_none());
        return;
    };
    let administrator = Database::connect(&url).await.unwrap();
    let run = async |statement: &str| administrator.execute_unprepared(statement).await.unwrap();
    let name = format!("essai_{}", std::process::id());
    run(&format!("CREATE USER {name} IDENTIFIED BY 'essai'")).await;
    let address = url.rsplit_once('@').unwrap().1.split_once('/').unwrap().0;
    let account = format!("mysql://{name}:essai@{address}?ssl-mode=REQUIRED");
    let connected = Database::connect(account).await.map(drop);
    run(&format!("DROP USER {name}")).await;
    connected.unwrap();
}
