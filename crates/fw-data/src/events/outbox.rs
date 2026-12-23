//! Enregistrement d'un événement avec la donnée qu'il annonce.

use std::sync::Arc;

use fw_runtime::event::Event;
use fw_runtime::{Error, ErrorKind, Result};
use sea_orm::{ActiveValue::Set, DatabaseTransaction, EntityTrait};
use uuid::Uuid;

use super::tables::outbox::{ActiveModel, Entity};

/// Événements d'un module, reçus par sa fonction `build`.
#[derive(Debug, Clone)]
pub struct Events {
    module: &'static str,
    subscribers: Arc<[&'static str]>,
}

impl Events {
    /// Prépare les événements d'un module pour ses abonnés.
    #[must_use]
    pub fn new(module: &'static str, subscribers: &[&'static str]) -> Self {
        Self {
            module,
            subscribers: subscribers.into(),
        }
    }

    /// Enregistre un événement dans la transaction qui écrit la donnée.
    ///
    /// Il n'existe que si cette transaction est validée.
    ///
    /// # Errors
    ///
    /// Renvoie une erreur si l'événement ne peut pas être écrit. La transaction doit alors être abandonnée.
    pub async fn record<E: Event>(
        &self,
        transaction: &DatabaseTransaction,
        event: &E,
    ) -> Result<()> {
        if self.subscribers.is_empty() {
            return Ok(());
        }
        let payload = serde_json::to_string(event).map_err(|error| {
            tracing::error!("événement {} : {error}", E::NAME);
            Error::new(
                ErrorKind::Invalid,
                "un événement ne peut pas être enregistré",
            )
        })?;
        let event_id = Uuid::new_v4().to_string();
        let rows = self.subscribers.iter().map(|subscriber| ActiveModel {
            module: Set(self.module.to_owned()),
            subscriber: Set((*subscriber).to_owned()),
            event_id: Set(event_id.clone()),
            name: Set(E::NAME.to_owned()),
            payload: Set(payload.clone()),
            attempts: Set(0),
            refusals: Set(0),
            next_attempt: Set(super::now()),
            failed: Set(false),
            ..Default::default()
        });
        let saved = Entity::insert_many(rows)
            .exec_without_returning(transaction)
            .await;
        saved.map(drop).map_err(|error| crate::error(&error))
    }
}
