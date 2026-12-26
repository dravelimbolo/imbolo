//! Liens entre plusieurs éléments, écrits en même temps sur chaque base prise en charge.

#![allow(clippy::unwrap_used)]

use std::sync::Arc;

use imbolo_data::join::Join;
use imbolo_data::migration::prelude::*;
use imbolo_data::sea_orm::{Database, DatabaseConnection, TransactionTrait};
use tokio::sync::Barrier;

const ARTICLES: &str = "essai_articles";
const LABELS: &str = "essai_etiquettes";
const JOIN: Join = Join::new("essai_articles_etiquettes");
/// Articles enregistrés en même temps.
const WRITERS: i64 = 4;

async fn run(database: &DatabaseConnection, statement: &str) {
    database.execute_unprepared(statement).await.unwrap();
}

async fn prepare(database: &DatabaseConnection) {
    let manager = SchemaManager::new(database);
    clean(database).await;
    for table in [ARTICLES, LABELS] {
        let create = format!("CREATE TABLE {table} (id BIGINT NOT NULL PRIMARY KEY)");
        run(database, &create).await;
    }
    run(
        database,
        &format!("INSERT INTO {LABELS} VALUES (1), (2), (3)"),
    )
    .await;
    JOIN.create(&manager, ARTICLES, LABELS).await.unwrap();
}

async fn clean(database: &DatabaseConnection) {
    for table in ["essai_articles_etiquettes", ARTICLES, LABELS] {
        run(database, &format!("DROP TABLE IF EXISTS {table}")).await;
    }
}

async fn linked(database: &DatabaseConnection, item: i64) -> Vec<i64> {
    let query = format!(
        "SELECT linked_id FROM essai_articles_etiquettes WHERE item_id = {item} ORDER BY linked_id"
    );
    let statement =
        imbolo_data::sea_orm::Statement::from_string(database.get_database_backend(), query);
    let rows = database.query_all_raw(statement).await.unwrap();
    let ids = rows.iter().map(|row| row.try_get("", "linked_id").unwrap());
    ids.collect()
}

async fn save(database: &DatabaseConnection, item: i64, ids: &[i64]) {
    let transaction = database.begin().await.unwrap();
    JOIN.replace(&transaction, item, ids).await.unwrap();
    transaction.commit().await.unwrap();
}

async fn replaces_only_what_changed(database: &DatabaseConnection) {
    run(database, &format!("INSERT INTO {ARTICLES} VALUES (100)")).await;
    for (ids, expected) in [
        (vec![2, 1, 2], vec![1, 2]),
        (vec![2, 3], vec![2, 3]),
        (vec![2, 3], vec![2, 3]),
        (vec![], vec![]),
    ] {
        save(database, 100, &ids).await;
        assert_eq!(linked(database, 100).await, expected);
    }
}

/// Chaque transaction efface ses anciens liens avant que les autres écrivent les leurs :
/// un verrou trop large les bloquerait toutes.
async fn creates_together(database: &DatabaseConnection) {
    let barrier = Arc::new(Barrier::new(usize::try_from(WRITERS).unwrap()));
    let writers = (1..=WRITERS).map(|item| {
        let (database, barrier) = (database.clone(), Arc::clone(&barrier));
        tokio::spawn(async move {
            let transaction = database.begin().await.unwrap();
            let insert = format!("INSERT INTO {ARTICLES} VALUES ({item})");
            transaction.execute_unprepared(&insert).await.unwrap();
            JOIN.replace(&transaction, item, &[]).await.unwrap();
            barrier.wait().await;
            JOIN.replace(&transaction, item, &[1, 2]).await.unwrap();
            transaction.commit().await.unwrap();
        })
    });
    for writer in writers.collect::<Vec<_>>() {
        writer.await.unwrap();
    }
    for item in 1..=WRITERS {
        assert_eq!(linked(database, item).await, [1, 2]);
    }
}

#[tokio::test]
async fn remplace_seulement_ce_qui_change() {
    let directory = tempfile::tempdir().unwrap();
    let file = directory.path().join("base.sqlite");
    let url = format!("sqlite://{}?mode=rwc", file.display());
    let database = Database::connect(&url).await.unwrap();
    prepare(&database).await;
    replaces_only_what_changed(&database).await;
}

/// SQLite n'accepte qu'une écriture à la fois : il n'est pas concerné par l'attente croisée.
#[tokio::test]
async fn enregistre_plusieurs_elements_en_meme_temps() {
    for variable in ["FW_TEST_POSTGRES_URL", "FW_TEST_MYSQL_URL"] {
        let Ok(url) = std::env::var(variable) else {
            assert!(
                std::env::var_os("FW_TEST_ALL_DATABASES").is_none(),
                "{variable}"
            );
            continue;
        };
        let database = Database::connect(&url).await.unwrap();
        prepare(&database).await;
        replaces_only_what_changed(&database).await;
        creates_together(&database).await;
        clean(&database).await;
    }
}
