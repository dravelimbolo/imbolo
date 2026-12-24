//! Exécution d'un travail réservé.

use std::sync::Arc;
use std::time::Duration;

use imbolo_runtime::job::Attempt;
use imbolo_runtime::{Error, ErrorKind, Result};
use sea_orm::UpdateMany;
use sea_orm::entity::prelude::*;
use sea_orm::sea_query::Expr;
use tokio::task::JoinSet;

use super::Stored;
use super::runner::Work;
use super::tables::task::{Column, Entity, Model};
use crate::retry::{LEASE, Retry, now};

/// Intervalle de renouvellement de la réservation, bien plus court qu'elle.
const RENEWAL: Duration = Duration::from_secs(15);

/// Travail en cours dans ce processus.
pub(super) struct Execution {
    database: DatabaseConnection,
    row: Model,
    worker: Arc<dyn Work>,
    renewal: Duration,
}

impl Execution {
    pub(super) fn new(database: DatabaseConnection, row: Model, worker: Arc<dyn Work>) -> Self {
        Self {
            database,
            row,
            worker,
            renewal: RENEWAL,
        }
    }

    /// Fait le travail, enregistre la suite et indique s'il est fait.
    pub(super) async fn run(self) -> bool {
        let Some(result) = self.work().await else {
            tracing::error!(
                "tâche {} {} : réservation perdue, travail abandonné",
                self.row.name,
                self.row.id
            );
            return false;
        };
        let saved = match &result {
            Ok(()) => self.remove().await,
            Err(error) => self.postpone(error).await,
        };
        if let Err(error) = saved {
            tracing::error!("tâche {} {} : {error}", self.row.name, self.row.id);
            return false;
        }
        result.is_ok()
    }

    /// Fait le travail en gardant sa réservation. `None` si un autre processus l'a reprise.
    async fn work(&self) -> Option<Result<()>> {
        let worker = Arc::clone(&self.worker);
        let payload = self.row.payload.clone();
        let attempt = Attempt {
            id: self.row.id,
            number: self.row.attempts,
        };
        // Isolé, une panique n'atteint pas les autres travaux. Abandonné, il s'arrête.
        let mut work = JoinSet::new();
        work.spawn(async move { worker.run(&payload, attempt).await });
        loop {
            tokio::select! {
                Some(ended) = work.join_next() => {
                    return Some(ended.unwrap_or_else(|_| {
                        Err(Error::new(ErrorKind::Internal, "le travail a paniqué"))
                    }));
                }
                () = tokio::time::sleep(self.renewal) => {
                    if !self.renew().await {
                        return None;
                    }
                }
            }
        }
    }

    /// Prolonge la réservation. Une base en panne ne prouve pas qu'elle est perdue.
    async fn renew(&self) -> bool {
        let update =
            Entity::update_many().col_expr(Column::NextAttempt, Expr::value(now() + LEASE));
        match self.mine(update).exec(&self.database).await {
            Ok(updated) => updated.rows_affected == 1,
            Err(error) => {
                tracing::error!("tâche {} {} : {error}", self.row.name, self.row.id);
                true
            }
        }
    }

    async fn remove(&self) -> Stored<()> {
        let delete = Entity::delete_many()
            .filter(Column::Id.eq(self.row.id))
            .filter(Column::Attempts.eq(self.row.attempts));
        delete.exec(&self.database).await.map(drop)
    }

    async fn postpone(&self, error: &Error) -> Stored<()> {
        let Model { id, name, .. } = &self.row;
        let retry = Retry::after(self.row.attempts, self.row.refusals, error);
        if retry.is_final {
            tracing::error!(
                "tâche {name} {id} mise de côté après {} échecs : {error}",
                retry.refusals
            );
        } else {
            tracing::warn!("tâche {name} {id} à recommencer : {error}");
        }
        let update = Entity::update_many()
            .col_expr(Column::NextAttempt, Expr::value(retry.next_attempt))
            .col_expr(Column::Refusals, Expr::value(retry.refusals))
            .col_expr(Column::Failed, Expr::value(retry.is_final));
        self.mine(update).exec(&self.database).await.map(drop)
    }

    /// Limite un changement à la réservation de ce processus.
    fn mine(&self, update: UpdateMany<Entity>) -> UpdateMany<Entity> {
        update
            .filter(Column::Id.eq(self.row.id))
            .filter(Column::Attempts.eq(self.row.attempts))
    }
}

#[cfg(test)]
mod tests {
    use imbolo_runtime::time::Instant;
    use sea_orm::Database;

    use super::*;
    use crate::migration::Migrator;
    use crate::{Kind, tasks};

    /// Travail plus long que la réservation donnée par le test.
    struct Long;

    #[async_trait::async_trait]
    impl Work for Long {
        async fn run(&self, _: &str, _: Attempt) -> Result<()> {
            tokio::time::sleep(Duration::from_millis(300)).await;
            Ok(())
        }
    }

    async fn reserved(directory: &tempfile::TempDir) -> (DatabaseConnection, Execution) {
        let path = directory.path().join("base.sqlite");
        let url = format!("sqlite://{}?mode=rwc", path.display());
        let database = Database::connect(url).await.unwrap();
        let migrator = Migrator::new("essai", Kind::Sqlite, Vec::new).with_tasks();
        migrator.apply(&database).await.unwrap();
        let mut row = tasks::row("essai.long", "null".to_owned(), 0, false);
        row.attempts = sea_orm::ActiveValue::Set(1);
        let row = Entity::insert(row)
            .exec_with_returning(&database)
            .await
            .unwrap();
        let mut execution = Execution::new(database.clone(), row, Arc::new(Long));
        execution.renewal = Duration::from_millis(50);
        (database, execution)
    }

    #[tokio::test]
    async fn garde_un_travail_long() {
        let directory = tempfile::tempdir().unwrap();
        let (database, execution) = reserved(&directory).await;
        let work = tokio::spawn(execution.run());
        tokio::time::sleep(Duration::from_millis(150)).await;
        let row = Entity::find().one(&database).await.unwrap().unwrap();
        let soon = Instant::now().seconds() * 1_000;
        assert!(row.next_attempt > soon + LEASE / 2, "réservation prolongée");
        assert!(work.await.unwrap());
        assert_eq!(Entity::find().count(&database).await.unwrap(), 0);
    }

    #[tokio::test]
    async fn abandonne_un_travail_repris_ailleurs() {
        let directory = tempfile::tempdir().unwrap();
        let (database, execution) = reserved(&directory).await;
        Entity::update_many()
            .col_expr(Column::Attempts, Expr::value(2))
            .exec(&database)
            .await
            .unwrap();
        assert!(!execution.run().await);
        let row = Entity::find().one(&database).await.unwrap().unwrap();
        assert_eq!((row.attempts, row.next_attempt), (2, 0), "ligne intacte");
    }
}
