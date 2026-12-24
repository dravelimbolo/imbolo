//! Fichiers joints sur chaque base prise en charge, avec le même scénario.

#![allow(clippy::unwrap_used, clippy::cognitive_complexity)]

use imbolo_data::files::{self, Files};
use imbolo_data::migration::prelude::SchemaManager;
use imbolo_data::sea_orm::{ConnectionTrait, Database};
use imbolo_runtime::file::{File, FileStore};

const TABLE: &str = "essai_produits_photo";

async fn scenario(url: &str) {
    let database = Database::connect(url).await.unwrap();
    let run = async |statement: &str| {
        database.execute_unprepared(statement).await.unwrap();
    };
    run("DROP TABLE IF EXISTS essai_produits_photo").await;
    run("DROP TABLE IF EXISTS essai_produits").await;
    run("CREATE TABLE essai_produits (id BIGINT NOT NULL PRIMARY KEY)").await;
    run("INSERT INTO essai_produits VALUES (1), (2)").await;
    let manager = SchemaManager::new(&database);
    let created = files::create_table(&manager, TABLE, "essai_produits").await;
    created.unwrap();

    let files = Files::new(database.clone(), TABLE);
    let small = File::new("été.png", b"\x89PNG\r\n\x1a\n".to_vec()).unwrap();
    let large = File::new("grand.bin", vec![7; 3 * 1024 * 1024]).unwrap();
    assert!(files.write(1, large).await.unwrap());
    assert_eq!(files.read(1).await.unwrap().unwrap().content.len(), 3 << 20);
    assert!(files.write(1, small.clone()).await.unwrap(), "remplacé");
    assert_eq!(files.read(1).await.unwrap(), Some(small.clone()));
    assert!(
        !files.write(9, small.clone()).await.unwrap(),
        "élément absent"
    );
    let described = files.describe(vec![1, 2]).await.unwrap();
    assert_eq!(described.get(&1), Some(&small.info));
    assert_eq!(described.len(), 1);
    assert!(files.describe(Vec::new()).await.unwrap().is_empty());

    assert!(files.write(2, small).await.unwrap());
    run("DELETE FROM essai_produits WHERE id = 2").await;
    assert_eq!(
        files.read(2).await.unwrap(),
        None,
        "supprimé avec l'élément"
    );
    assert!(files.remove(1).await.unwrap());
    assert!(!files.remove(1).await.unwrap());
    files::drop_table(&manager, TABLE).await.unwrap();
}

#[tokio::test]
async fn garde_les_fichiers_sur_chaque_base() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("base.sqlite");
    scenario(&format!("sqlite://{}?mode=rwc", path.display())).await;
    for variable in ["FW_TEST_POSTGRES_URL", "FW_TEST_MYSQL_URL"] {
        match std::env::var(variable) {
            Ok(url) => scenario(&url).await,
            Err(_) => assert!(
                std::env::var_os("FW_TEST_ALL_DATABASES").is_none(),
                "{variable}"
            ),
        }
    }
}
