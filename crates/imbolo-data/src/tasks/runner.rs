//! Recherche des travaux arrivés à échéance.

use std::collections::{BTreeMap, HashMap};
use std::marker::PhantomData;
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use imbolo_runtime::job::{Attempt, Job, Schedule, Worker};
use imbolo_runtime::time::Instant;
use imbolo_runtime::{Error, ErrorKind, Result};
use sea_orm::entity::prelude::*;
use sea_orm::sea_query::Expr;
use sea_orm::{QueryOrder, QuerySelect};
use tokio::task::JoinSet;

use super::execution::Execution;
use super::planning::Planned;
use super::tables::task::{Column, Entity, Model};
use super::{Stored, milliseconds};
use crate::retry::{self, LEASE, now};

/// Attente entre deux recherches.
const IDLE: Duration = Duration::from_millis(500);
/// Travaux qu'un module fait en même temps, pour qu'un travail long n'arrête pas les autres.
const SIMULTANEOUS: usize = 4;

/// Travaux qu'un module sait faire, rendus par sa fonction `build`.
pub struct Tasks {
    database: DatabaseConnection,
    workers: HashMap<&'static str, Arc<dyn Work>>,
    planned: BTreeMap<&'static str, Planned>,
}

impl Tasks {
    /// Prépare les travaux d'un module, sur sa propre base.
    #[must_use]
    pub fn new(database: DatabaseConnection) -> Self {
        Self {
            database,
            workers: HashMap::new(),
            planned: BTreeMap::new(),
        }
    }

    /// Fait un type de travail.
    ///
    /// # Panics
    ///
    /// Interrompt le démarrage si ce nom de tâche est déjà pris dans le module.
    #[must_use]
    pub fn on<J: Job>(mut self, worker: impl Worker<J>) -> Self {
        let worker = Typed {
            worker,
            job: PhantomData,
        };
        let known = self.workers.insert(J::NAME, Arc::new(worker));
        assert!(
            known.is_none(),
            "la tâche {} est déclarée deux fois",
            J::NAME
        );
        self
    }

    /// Fait un travail aux moments prévus. Un type de travail a une seule planification.
    ///
    /// # Panics
    ///
    /// Interrompt le démarrage si ce nom de tâche est déjà pris ou si son contenu ne peut pas être enregistré.
    #[must_use]
    pub fn planned<J: Job>(mut self, schedule: Schedule, job: &J, worker: impl Worker<J>) -> Self {
        let payload = retry::payload(J::NAME, job)
            .unwrap_or_else(|error| panic!("tâche {} : {error}", J::NAME));
        self.planned.insert(J::NAME, Planned { schedule, payload });
        self.on(worker)
    }

    /// Travaille sans fin. Un travail interrompu par l'arrêt du processus recommence plus tard.
    pub async fn run(self) {
        self.prepare_when_possible().await;
        let mut active = JoinSet::new();
        loop {
            if let Err(error) = self.start_due(now(), &mut active).await {
                tracing::error!("recherche des tâches : {error}");
            }
            tokio::select! {
                () = tokio::time::sleep(IDLE) => {}
                Some(_) = active.join_next() => {}
            }
        }
    }

    async fn prepare_when_possible(&self) {
        while let Err(error) = self.prepare(Instant::now()).await {
            tracing::error!("planification des tâches : {error}");
            tokio::time::sleep(IDLE).await;
        }
    }

    /// Enregistre les planifications nouvelles ou modifiées, sans rien faire partir.
    ///
    /// # Errors
    ///
    /// Renvoie une erreur si la base est inaccessible.
    pub async fn prepare(&self, moment: Instant) -> Stored<()> {
        for (name, planned) in &self.planned {
            planned.save(name, moment, &self.database).await?;
        }
        Ok(())
    }

    /// Fait les travaux arrivés à échéance à ce moment, attend leur fin et rend le nombre de réussites.
    ///
    /// Un appel fait au plus quatre travaux.
    ///
    /// # Errors
    ///
    /// Renvoie une erreur si la base est inaccessible.
    pub async fn run_due(&self, moment: Instant) -> Stored<usize> {
        let mut active = JoinSet::new();
        self.start_due(milliseconds(moment), &mut active).await?;
        let done = active.join_all().await;
        Ok(done.into_iter().filter(|is_done| *is_done).count())
    }

    async fn start_due(&self, now: i64, active: &mut JoinSet<bool>) -> Stored<()> {
        while active.try_join_next().is_some() {}
        for (name, planned) in &self.planned {
            planned.start(name, now, &self.database).await?;
        }
        let free = SIMULTANEOUS.saturating_sub(active.len());
        let due = Entity::find()
            .filter(Column::Name.is_in(self.workers.keys().copied()))
            .filter(Column::Failed.eq(false))
            .filter(Column::NextAttempt.lte(now))
            .order_by_asc(Column::NextAttempt)
            .order_by_asc(Column::Id)
            .limit(free as u64);
        for row in due.all(&self.database).await? {
            let Some(worker) = self.workers.get(row.name.as_str()) else {
                continue;
            };
            if let Some(row) = self.reserve(row, now).await? {
                let execution = Execution::new(self.database.clone(), row, Arc::clone(worker));
                active.spawn(execution.run());
            }
        }
        Ok(())
    }

    /// Réserve un travail. Un seul processus y parvient.
    async fn reserve(&self, mut row: Model, now: i64) -> Stored<Option<Model>> {
        let updated = Entity::update_many()
            .col_expr(Column::NextAttempt, Expr::value(now + LEASE))
            .col_expr(Column::Attempts, Expr::value(row.attempts + 1))
            .filter(Column::Id.eq(row.id))
            .filter(Column::Attempts.eq(row.attempts))
            .filter(Column::NextAttempt.eq(row.next_attempt))
            .exec(&self.database)
            .await?;
        row.attempts += 1;
        Ok((updated.rows_affected == 1).then_some(row))
    }
}

/// Travail dont le type est effacé.
#[async_trait]
pub(super) trait Work: Send + Sync {
    async fn run(&self, payload: &str, attempt: Attempt) -> Result<()>;
}

struct Typed<J, W> {
    worker: W,
    job: PhantomData<fn(J)>,
}

#[async_trait]
impl<J: Job, W: Worker<J>> Work for Typed<J, W> {
    async fn run(&self, payload: &str, attempt: Attempt) -> Result<()> {
        let job = serde_json::from_str(payload).map_err(|error| {
            tracing::error!("tâche {} illisible : {error}", J::NAME);
            Error::new(ErrorKind::Invalid, "tâche illisible")
        })?;
        self.worker.run(job, attempt).await
    }
}
