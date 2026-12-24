//! Travaux enregistrés avec les données, puis faits en dehors des demandes.
//!
//! Chaque travail est fait au moins une fois, sans ordre garanti.

mod execution;
mod migration;
mod planning;
mod runner;
mod tables;

pub(crate) use migration::TaskMigrator;
pub use runner::Tasks;

use imbolo_runtime::Result;
use imbolo_runtime::job::Job;
use imbolo_runtime::time::Instant;
use sea_orm::{ActiveValue::Set, ConnectionTrait, DbErr, EntityTrait};

use crate::retry;
use tables::task::{ActiveModel, Entity};

/// Réponse de la base.
type Stored<T> = std::result::Result<T, DbErr>;

/// Confie un travail à la base, à faire dès que possible.
///
/// Dans une transaction, il n'existe que si elle est validée.
///
/// # Errors
///
/// Renvoie une erreur si le travail ne peut pas être écrit. La transaction doit alors être abandonnée.
pub async fn add<J: Job>(database: &impl ConnectionTrait, job: &J) -> Result<()> {
    insert(database, job, retry::now()).await
}

/// Confie un travail à la base, à faire à partir de ce moment.
///
/// # Errors
///
/// Renvoie une erreur dans les mêmes cas que [`add`].
pub async fn add_at<J: Job>(
    database: &impl ConnectionTrait,
    job: &J,
    moment: Instant,
) -> Result<()> {
    insert(database, job, milliseconds(moment)).await
}

async fn insert<J: Job>(database: &impl ConnectionTrait, job: &J, due: i64) -> Result<()> {
    let row = row(J::NAME, retry::payload(J::NAME, job)?, due, false);
    let saved = Entity::insert(row).exec_without_returning(database).await;
    saved.map(drop).map_err(|error| crate::error(&error))
}

fn row(name: &str, payload: String, due: i64, is_planned: bool) -> ActiveModel {
    ActiveModel {
        name: Set(name.to_owned()),
        payload: Set(payload),
        planned: Set(is_planned),
        attempts: Set(0),
        refusals: Set(0),
        next_attempt: Set(due),
        failed: Set(false),
        ..Default::default()
    }
}

fn milliseconds(moment: Instant) -> i64 {
    moment.seconds().saturating_mul(1_000)
}
