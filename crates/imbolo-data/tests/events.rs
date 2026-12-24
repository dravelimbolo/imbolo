//! Événements sur chaque base prise en charge, avec le même scénario.

#![allow(clippy::unwrap_used)]

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use async_trait::async_trait;
use imbolo_data::Kind;
use imbolo_data::events::{Events, Handler, Relay, Subscriptions};
use imbolo_data::migration::Migrator;
use imbolo_data::sea_orm::{
    ConnectionTrait, Database, DatabaseConnection, DatabaseTransaction, TransactionTrait,
};
use imbolo_runtime::event::{Envelope, Event, Receipt, Subscriber};
use imbolo_runtime::{Error, ErrorKind, Result};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Passee {
    quantite: i64,
}

impl Event for Passee {
    const NAME: &'static str = "commandes.passee";
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Autre;

impl Event for Autre {
    const NAME: &'static str = "commandes.autre";
}

/// Retire la quantité du stock, puis échoue si on le lui demande.
struct Retirer {
    refusals: AtomicUsize,
}

#[async_trait]
impl Handler<Passee> for Retirer {
    async fn handle(&self, event: Passee, transaction: &DatabaseTransaction) -> Result<()> {
        let update = format!("UPDATE essai_stock SET reste = reste - {}", event.quantite);
        let done = transaction.execute_unprepared(&update).await;
        done.map_err(|error| imbolo_data::error(&error))?;
        let left = self
            .refusals
            .try_update(Ordering::SeqCst, Ordering::SeqCst, |n| n.checked_sub(1));
        match left {
            Ok(_) => Err(Error::new(ErrorKind::Unavailable, "essai")),
            Err(_) => Ok(()),
        }
    }
}

/// Livre deux fois chaque événement, comme après une réponse perdue.
struct Twice(Subscriptions);

impl Subscriber for Twice {
    fn receive<'a>(&'a self, envelope: &'a Envelope) -> Receipt<'a> {
        Box::pin(async move {
            self.0.receive(envelope).await?;
            self.0.receive(envelope).await
        })
    }
}

/// Répond toujours par la même erreur.
struct Fail(ErrorKind);

impl Subscriber for Fail {
    fn receive<'a>(&'a self, _: &'a Envelope) -> Receipt<'a> {
        Box::pin(async { Err(Error::new(self.0, "essai")) })
    }
}

async fn number(database: &DatabaseConnection, query: &str) -> i64 {
    let statement =
        imbolo_data::sea_orm::Statement::from_string(database.get_database_backend(), query);
    let row = database.query_one_raw(statement).await.unwrap().unwrap();
    row.try_get_by_index(0).unwrap()
}

async fn record(database: &DatabaseConnection, events: &Events, commit: bool) {
    let transaction = database.begin().await.unwrap();
    let insert = "INSERT INTO essai_commandes VALUES (1)";
    transaction.execute_unprepared(insert).await.unwrap();
    events
        .record(&transaction, &Passee { quantite: 2 })
        .await
        .unwrap();
    events.record(&transaction, &Autre).await.unwrap();
    if commit {
        transaction.commit().await.unwrap();
    } else {
        transaction.rollback().await.unwrap();
    }
}

async fn force_due(database: &DatabaseConnection) {
    database
        .execute_unprepared("UPDATE fw_outbox SET next_attempt = 0")
        .await
        .unwrap();
}

async fn prepare(kind: Kind, url: &str) -> DatabaseConnection {
    let database = Database::connect(url).await.unwrap();
    for table in [
        "fw_outbox",
        "fw_inbox",
        "fw_event_migrations",
        "essai_stock",
        "essai_commandes",
    ] {
        database
            .execute_unprepared(&format!("DROP TABLE IF EXISTS {table}"))
            .await
            .unwrap();
    }
    for statement in [
        "CREATE TABLE essai_stock (reste BIGINT)",
        "CREATE TABLE essai_commandes (quantite BIGINT)",
        "INSERT INTO essai_stock VALUES (10)",
    ] {
        database.execute_unprepared(statement).await.unwrap();
    }
    // Deux modules d'une même base partagent les tables d'événements.
    for module in ["essai_commandes", "essai_stock"] {
        let migrator = Migrator::new(module, kind, Vec::new).with_events();
        migrator.apply(&database).await.unwrap();
        assert_eq!(migrator.apply(&database).await.unwrap(), 0);
    }
    database
}

async fn scenario(kind: Kind, url: &str) {
    let database = prepare(kind, url).await;
    let events = Events::new("commandes", &["stock", "audit"]);
    record(&database, &events, false).await;
    assert_eq!(number(&database, "SELECT COUNT(*) FROM fw_outbox").await, 0);
    record(&database, &events, true).await;
    assert_eq!(number(&database, "SELECT COUNT(*) FROM fw_outbox").await, 4);

    delivers_once(&database).await;
    sets_refusals_aside(&database).await;
}

/// Le premier essai échoue : ni effet, ni reçu. Le suivant agit une seule fois.
async fn delivers_once(database: &DatabaseConnection) {
    let handler = Retirer {
        refusals: AtomicUsize::new(1),
    };
    let stock = Subscriptions::new("stock", database.clone()).on::<Passee>(handler);
    let stock = Relay::new(
        database.clone(),
        "commandes",
        "stock",
        Arc::new(Twice(stock)),
    );
    // L'autre événement est ignoré, donc compté comme livré.
    assert_eq!(stock.deliver_due().await.unwrap(), 1);
    assert_eq!(number(database, "SELECT reste FROM essai_stock").await, 10);
    assert_eq!(number(database, "SELECT COUNT(*) FROM fw_inbox").await, 0);
    assert_eq!(
        stock.deliver_due().await.unwrap(),
        0,
        "l'essai suivant attend son heure"
    );
    force_due(database).await;
    assert_eq!(stock.deliver_due().await.unwrap(), 1);
    assert_eq!(
        number(database, "SELECT reste FROM essai_stock").await,
        8,
        "un seul effet"
    );
}

/// Un refus répété met la livraison de côté sans gêner l'autre abonné.
async fn sets_refusals_aside(database: &DatabaseConnection) {
    let fail = async |kind, times| {
        let target = Arc::new(Fail(kind));
        let audit = Relay::new(database.clone(), "commandes", "audit", target);
        for _ in 0..times {
            force_due(database).await;
            assert_eq!(audit.deliver_due().await.unwrap(), 0);
        }
    };
    // Une longue panne ne consomme pas les essais accordés aux refus.
    fail(ErrorKind::Unavailable, 12).await;
    fail(ErrorKind::Invalid, 9).await;
    let aside = "SELECT COUNT(*) FROM fw_outbox WHERE failed";
    assert_eq!(number(database, aside).await, 0);
    fail(ErrorKind::Invalid, 1).await;
    force_due(database).await;
    let waiting = "SELECT COUNT(*) FROM fw_outbox WHERE refusals = 10 AND failed";
    assert_eq!(number(database, waiting).await, 2);
}

/// Deux processus livrent en même temps : chaque événement part une fois.
#[tokio::test]
async fn deux_processus_se_partagent_les_livraisons() {
    struct Count(AtomicUsize);
    impl Subscriber for Count {
        fn receive<'a>(&'a self, _: &'a Envelope) -> Receipt<'a> {
            Box::pin(async {
                self.0.fetch_add(1, Ordering::SeqCst);
                tokio::time::sleep(std::time::Duration::from_millis(5)).await;
                Ok(())
            })
        }
    }
    let directory = tempfile::tempdir().unwrap();
    let url = format!(
        "sqlite://{}/base.sqlite?mode=rwc",
        directory.path().display()
    );
    let database = Database::connect(&url).await.unwrap();
    database
        .execute_unprepared("CREATE TABLE essai_commandes (quantite BIGINT)")
        .await
        .unwrap();
    let migrator = Migrator::new("commandes", Kind::Sqlite, Vec::new).with_events();
    migrator.apply(&database).await.unwrap();
    let events = Events::new("commandes", &["stock"]);
    for _ in 0..5 {
        record(&database, &events, true).await;
    }
    let target = Arc::new(Count(AtomicUsize::new(0)));
    let relay = || {
        Relay::new(
            database.clone(),
            "commandes",
            "stock",
            Arc::clone(&target) as _,
        )
    };
    let (first, second) = (relay(), relay());
    let (first, second) = tokio::join!(first.deliver_due(), second.deliver_due());
    assert_eq!(first.unwrap() + second.unwrap(), 10);
    assert_eq!(target.0.load(Ordering::SeqCst), 10);
}

#[tokio::test]
async fn livre_une_seule_fois_l_effet_sur_chaque_base() {
    let directory = tempfile::tempdir().unwrap();
    let url = format!(
        "sqlite://{}/base.sqlite?mode=rwc",
        directory.path().display()
    );
    scenario(Kind::Sqlite, &url).await;
    for (kind, variable) in [
        (Kind::Postgres, "FW_TEST_POSTGRES_URL"),
        (Kind::Mysql, "FW_TEST_MYSQL_URL"),
    ] {
        match std::env::var(variable) {
            Ok(url) => scenario(kind, &url).await,
            Err(_) => assert!(
                std::env::var_os("FW_TEST_ALL_DATABASES").is_none(),
                "{variable}"
            ),
        }
    }
}
