//! Livraison des événements enregistrés.

use std::sync::Arc;
use std::time::Duration;

use imbolo_runtime::event::{Envelope, Subscriber};
use sea_orm::entity::prelude::*;
use sea_orm::sea_query::Expr;
use sea_orm::{DatabaseConnection, QueryOrder, QuerySelect};

use super::tables::outbox::{Column, Entity, Model};
use crate::retry::{LEASE, Retry, now};

/// Attente quand il n'y a rien à livrer.
const IDLE: Duration = Duration::from_millis(250);
const BATCH: u64 = 20;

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
        let retry = Retry::after(attempts, row.refusals, &error);
        if retry.is_final {
            tracing::error!(
                "événement {} {} mis de côté : {} l'a refusé {} fois : {error}",
                envelope.name,
                envelope.id,
                self.subscriber,
                retry.refusals
            );
        }
        Entity::update_many()
            .col_expr(Column::NextAttempt, Expr::value(retry.next_attempt))
            .col_expr(Column::Refusals, Expr::value(retry.refusals))
            .col_expr(Column::Failed, Expr::value(retry.is_final))
            .filter(Column::Id.eq(row.id))
            .exec(&self.database)
            .await?;
        Ok(false)
    }
}
