//! Tâches de fond et planifiées sur chaque base prise en charge, avec le même scénario.

// Un test asynchrone compte chaque `await` et chaque `assert` comme un embranchement.
#![allow(clippy::unwrap_used, clippy::cognitive_complexity)]

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use async_trait::async_trait;
use imbolo_data::Kind;
use imbolo_data::migration::Migrator;
use imbolo_data::sea_orm::{
    ConnectionTrait, Database, DatabaseConnection, Statement, TransactionTrait,
};
use imbolo_data::tasks::{self, Tasks};
use imbolo_runtime::job::{Attempt, Job, Schedule, Worker};
use imbolo_runtime::time::Instant;
use imbolo_runtime::{Error, ErrorKind, Result};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Export {
    produit: i64,
}

impl Job for Export {
    const NAME: &'static str = "catalogue.exporter";
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Nettoyage;

impl Job for Nettoyage {
    const NAME: &'static str = "catalogue.nettoyer";
}

/// Compte les travaux faits. Le produit choisit la réponse.
#[derive(Clone, Default)]
struct Count(Arc<AtomicUsize>);

impl Count {
    fn done(&self) -> usize {
        self.0.load(Ordering::SeqCst)
    }
}

#[async_trait]
impl Worker<Export> for Count {
    async fn run(&self, job: Export, attempt: Attempt) -> Result<()> {
        match job.produit {
            -1 => panic!("essai"),
            -2 => return Err(Error::new(ErrorKind::Unavailable, "essai")),
            -3 if attempt.number == 1 => return Err(Error::new(ErrorKind::Invalid, "essai")),
            _ => {}
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
        self.0.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }
}

#[async_trait]
impl Worker<Nettoyage> for Count {
    async fn run(&self, _: Nettoyage, _: Attempt) -> Result<()> {
        self.0.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }
}

fn at(text: &str) -> Instant {
    serde_json::from_value(text.into()).unwrap()
}

fn sqlite(directory: &tempfile::TempDir) -> String {
    let path = directory.path().join("base.sqlite");
    format!("sqlite://{}?mode=rwc", path.display())
}

async fn number(database: &DatabaseConnection, query: &str) -> i64 {
    let statement = Statement::from_string(database.get_database_backend(), query);
    let row = database.query_one_raw(statement).await.unwrap().unwrap();
    row.try_get_by_index(0).unwrap()
}

async fn waiting(database: &DatabaseConnection) -> i64 {
    number(database, "SELECT COUNT(*) FROM fw_tasks").await
}

async fn change(database: &DatabaseConnection, statement: &str) {
    database.execute_unprepared(statement).await.unwrap();
}

async fn prepare(kind: Kind, url: &str) -> DatabaseConnection {
    let database = Database::connect(url).await.unwrap();
    for table in ["fw_tasks", "fw_schedules", "fw_task_migrations"] {
        change(&database, &format!("DROP TABLE IF EXISTS {table}")).await;
    }
    // Deux modules d'une même base partagent les tables.
    for module in ["essai_catalogue", "essai_ventes"] {
        let migrator = Migrator::new(module, kind, Vec::new).with_tasks();
        migrator.apply(&database).await.unwrap();
        assert_eq!(migrator.apply(&database).await.unwrap(), 0);
    }
    database
}

async fn scenario(kind: Kind, url: &str) {
    let database = prepare(kind, url).await;
    follows_the_transaction(&database).await;
    retries_failures(&database).await;
    shares_the_work(&database).await;
    follows_the_schedule(&database).await;
}

async fn follows_the_transaction(database: &DatabaseConnection) {
    let count = Count::default();
    let runner = Tasks::new(database.clone()).on::<Export>(count.clone());
    let transaction = database.begin().await.unwrap();
    let job = Export { produit: 1 };
    tasks::add(&transaction, &job).await.unwrap();
    transaction.rollback().await.unwrap();
    assert_eq!(waiting(database).await, 0);

    let transaction = database.begin().await.unwrap();
    tasks::add(&transaction, &job).await.unwrap();
    transaction.commit().await.unwrap();
    // Un travail sans exécutant dans ce module attend le sien.
    tasks::add(database, &Nettoyage).await.unwrap();
    let later = at("2100-01-01T00:00:00Z");
    tasks::add_at(database, &job, later).await.unwrap();
    assert_eq!(runner.run_due(soon()).await.unwrap(), 1);
    assert_eq!((count.done(), waiting(database).await), (1, 2));
    assert_eq!(runner.run_due(later).await.unwrap(), 1);
    change(database, "DELETE FROM fw_tasks").await;
}

/// Une seconde de marge : `Instant` n'a pas de fraction.
fn soon() -> Instant {
    Instant::from_seconds(Instant::now().seconds() + 1).unwrap()
}

/// Une panique et une panne n'empêchent pas les autres travaux.
async fn retries_failures(database: &DatabaseConnection) {
    let count = Count::default();
    let runner = Tasks::new(database.clone()).on::<Export>(count.clone());
    for produit in [-1, -2, -3, 4] {
        tasks::add(database, &Export { produit }).await.unwrap();
    }
    assert_eq!(runner.run_due(soon()).await.unwrap(), 1);
    assert_eq!(waiting(database).await, 3, "les échecs attendent");
    let due = "UPDATE fw_tasks SET next_attempt = 0";
    change(database, due).await;
    assert_eq!(runner.run_due(soon()).await.unwrap(), 1);
    assert_eq!((count.done(), waiting(database).await), (2, 2));
    for _ in 0..9 {
        change(database, due).await;
        runner.run_due(soon()).await.unwrap();
    }
    let aside = "SELECT COUNT(*) FROM fw_tasks WHERE failed AND refusals = 10";
    assert_eq!(number(database, aside).await, 1, "la panique répétée");
    let down = "SELECT COUNT(*) FROM fw_tasks WHERE NOT failed AND refusals = 0";
    assert_eq!(number(database, down).await, 1, "la panne attend toujours");
    change(database, "DELETE FROM fw_tasks").await;
}

/// Deux processus cherchent en même temps : chaque travail est fait une fois.
async fn shares_the_work(database: &DatabaseConnection) {
    let count = Count::default();
    let runner = || Tasks::new(database.clone()).on::<Export>(count.clone());
    let (first, second) = (runner(), runner());
    for produit in 0..12 {
        tasks::add(database, &Export { produit }).await.unwrap();
    }
    let mut done = 0;
    while waiting(database).await > 0 {
        let moment = soon();
        let (first, second) = tokio::join!(first.run_due(moment), second.run_due(moment));
        done += first.unwrap() + second.unwrap();
    }
    assert_eq!((done, count.done()), (12, 12));
}

async fn follows_the_schedule(database: &DatabaseConnection) {
    let count = Count::default();
    let runner =
        |schedule| Tasks::new(database.clone()).planned(schedule, &Nettoyage, count.clone());
    let (first, second) = (runner(Schedule::daily(3, 0)), runner(Schedule::daily(3, 0)));
    let start = at("2026-12-24T10:00:00Z");
    let (one, two) = tokio::join!(first.prepare(start), second.prepare(start));
    one.unwrap();
    two.unwrap();
    assert_eq!(first.run_due(start).await.unwrap(), 0, "rien au démarrage");

    // Trois nuits d'arrêt : un seul départ, même avec deux processus.
    let back = at("2026-12-27T10:00:00Z");
    let (one, two) = tokio::join!(first.run_due(back), second.run_due(back));
    assert_eq!(one.unwrap() + two.unwrap(), 1);
    assert_eq!(first.run_due(back).await.unwrap(), 0);
    assert_eq!(count.done(), 1);

    // Le départ précédent attend encore : pas de second travail.
    let night = at("2026-12-28T03:00:00Z");
    let paused = Tasks::new(database.clone()).on::<Export>(count.clone());
    assert_eq!(paused.run_due(night).await.unwrap(), 0);
    change(
        database,
        "INSERT INTO fw_tasks (name, payload, planned, attempts, refusals, next_attempt, failed) VALUES ('catalogue.nettoyer', 'null', TRUE, 3, 0, 9000000000000, FALSE)",
    )
    .await;
    assert_eq!(first.run_due(night).await.unwrap(), 0);
    assert_eq!(waiting(database).await, 1);
    change(database, "DELETE FROM fw_tasks").await;

    // Une planification modifiée dans le code remplace l'ancienne.
    let changed = runner(Schedule::daily(5, 0));
    changed.prepare(night).await.unwrap();
    let early = at("2026-12-28T04:59:59Z");
    assert_eq!(changed.run_due(early).await.unwrap(), 0);
    let hour = at("2026-12-28T05:00:00Z");
    assert_eq!(changed.run_due(hour).await.unwrap(), 1);
}

#[tokio::test]
#[should_panic(expected = "la tâche catalogue.nettoyer est déclarée deux fois")]
async fn refuse_deux_planifications_du_meme_travail() {
    let database = Database::connect("sqlite::memory:").await.unwrap();
    let count = Count::default();
    let _ = Tasks::new(database)
        .planned(Schedule::daily(8, 0), &Nettoyage, count.clone())
        .planned(Schedule::daily(18, 0), &Nettoyage, count);
}

/// Un travail long laisse une place aux autres.
#[tokio::test]
async fn un_travail_long_ne_retient_pas_les_autres() {
    struct Slow(Count);
    #[async_trait]
    impl Worker<Export> for Slow {
        async fn run(&self, job: Export, attempt: Attempt) -> Result<()> {
            if job.produit == 0 {
                tokio::time::sleep(Duration::from_mins(1)).await;
            }
            self.0.run(job, attempt).await
        }
    }
    let directory = tempfile::tempdir().unwrap();
    let database = prepare(Kind::Sqlite, &sqlite(&directory)).await;
    for produit in 0..8 {
        tasks::add(&database, &Export { produit }).await.unwrap();
    }
    let count = Count::default();
    let runner = Tasks::new(database.clone()).on::<Export>(Slow(count.clone()));
    let running = tokio::spawn(runner.run());
    let others = async {
        while count.done() < 7 {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    };
    tokio::time::timeout(Duration::from_secs(20), others)
        .await
        .unwrap();
    running.abort();
}

#[tokio::test]
async fn fait_les_memes_taches_sur_chaque_base() {
    let directory = tempfile::tempdir().unwrap();
    scenario(Kind::Sqlite, &sqlite(&directory)).await;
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
