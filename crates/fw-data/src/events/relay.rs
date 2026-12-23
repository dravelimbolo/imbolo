//! Livraison des événements enregistrés.

use std::sync::Arc;
use std::time::Duration;

use fw_runtime::ErrorKind;
use fw_runtime::event::{Envelope, Subscriber};
use sea_orm::entity::prelude::*;
use sea_orm::sea_query::Expr;
use sea_orm::{DatabaseConnection, QueryOrder, QuerySelect};

use super::now;
use super::tables::outbox::{Column, Entity, Model};

/// Attente quand il n'y a rien à livrer.
const IDLE: Duration = Duration::from_millis(250);
/// Durée pendant laquelle un autre processus ne reprend pas une livraison.
const LEASE: i64 = 60_000;
const BATCH: u64 = 20;
const FIRST_DELAY: i64 = 1_000;
const MAXIMUM_DELAY: i64 = 300_000;
/// Refus acceptés avant de mettre un événement de côté.
const REFUSALS: i32 = 10;

/// Livre à un abonné les événements d'un module. Chaque abonné a sa propre tâche.
pub struct Relay {
    database: DatabaseConnection,
    module: &'static str,
    subscriber: &'static str,
    target: Arc<dyn Subscriber>,
}

impl Relay {
    /// Prépare la livraison depuis la base du module émetteur.
    #[must_use]
    pub fn new(
        database: DatabaseConnection,
        module: &'static str,
        subscriber: &'static str,
        target: Arc<dyn Subscriber>,
    ) -> Self {
        Self {
            database,
            module,
            subscriber,
            target,
        }
    }

    /// Livre sans fin. L'interrompre à tout moment ne perd aucun événement.
    pub async fn run(self) {
        loop {
            match self.deliver_due().await {
                Ok(0) => {}
                Ok(_) => continue,
                Err(error) => tracing::error!("événements de {} : {error}", self.module),
            }
            tokio::time::sleep(IDLE).await;
        }
    }

    /// Tente chaque livraison arrivée à échéance et rend le nombre de réussites.
    ///
    /// # Errors
    ///
    /// Renvoie une erreur si la base de l'émetteur est inaccessible.
    pub async fn deliver_due(&self) -> Result<usize, DbErr> {
        let due = Entity::find()
            .filter(Column::Module.eq(self.module))
            .filter(Column::Subscriber.eq(self.subscriber))
            .filter(Column::Failed.eq(false))
            .filter(Column::NextAttempt.lte(now()))
            .order_by_asc(Column::NextAttempt)
            .order_by_asc(Column::Id)
            .limit(BATCH);
        let mut delivered = 0;
        for row in due.all(&self.database).await? {
            if self.reserve(&row).await? && self.deliver(row).await? {
                delivered += 1;
            }
        }
        Ok(delivered)
    }

    /// Réserve une livraison. Un seul processus y parvient.
    async fn reserve(&self, row: &Model) -> Result<bool, DbErr> {
        let updated = Entity::update_many()
            .col_expr(Column::NextAttempt, Expr::value(now() + LEASE))
            .col_expr(Column::Attempts, Expr::value(row.attempts + 1))
            .filter(Column::Id.eq(row.id))
            .filter(Column::Attempts.eq(row.attempts))
            .filter(Column::NextAttempt.eq(row.next_attempt))
            .exec(&self.database)
            .await?;
        Ok(updated.rows_affected == 1)
    }

    async fn deliver(&self, row: Model) -> Result<bool, DbErr> {
        let envelope = Envelope {
            id: row.event_id,
            name: row.name,
            payload: row.payload,
        };
        let Err(error) = self.target.receive(&envelope).await else {
            Entity::delete_by_id(row.id).exec(&self.database).await?;
            return Ok(true);
        };
        let attempts = row.attempts + 1;
        // Un abonné arrêté finit par revenir. Un refus répété demande une correction.
        let refusals = row.refusals + i32::from(error.kind != ErrorKind::Unavailable);
        let is_final = refusals >= REFUSALS;
        if is_final {
            tracing::error!(
                "événement {} {} mis de côté : {} l'a refusé {refusals} fois : {error}",
                envelope.name,
                envelope.id,
                self.subscriber
            );
        }
        Entity::update_many()
            .col_expr(Column::NextAttempt, Expr::value(now() + delay(attempts)))
            .col_expr(Column::Refusals, Expr::value(refusals))
            .col_expr(Column::Failed, Expr::value(is_final))
            .filter(Column::Id.eq(row.id))
            .exec(&self.database)
            .await?;
        Ok(false)
    }
}

/// Attente doublée à chaque échec, dans une limite.
fn delay(attempts: i32) -> i64 {
    let doublings = u32::try_from(attempts - 1).unwrap_or_default().min(20);
    (FIRST_DELAY << doublings).min(MAXIMUM_DELAY)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn espace_les_essais_dans_une_limite() {
        let delays = [1, 2, 3, 10, i32::MAX].map(delay);
        assert_eq!(delays, [1_000, 2_000, 4_000, 300_000, 300_000]);
    }
}
