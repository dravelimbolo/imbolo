//! Réception des événements par un module abonné.

use std::collections::HashMap;
use std::marker::PhantomData;

use async_trait::async_trait;
use imbolo_runtime::event::{Envelope, Event, Receipt, Subscriber};
use imbolo_runtime::{Error, ErrorKind, Result};
use sea_orm::{
    ActiveValue::Set, DatabaseConnection, DatabaseTransaction, DbErr, EntityTrait, SqlErr,
    TransactionTrait,
};

use super::tables::inbox::{ActiveModel, Entity};
use crate::retry::now;

/// Réaction d'un module à un événement.
#[async_trait]
pub trait Handler<E: Event>: Send + Sync + 'static {
    /// Applique l'effet dans la transaction donnée, validée avec le reçu.
    ///
    /// Une erreur annule tout et la livraison est retentée.
    async fn handle(&self, event: E, transaction: &DatabaseTransaction) -> Result<()>;
}

/// Événements qu'un module écoute, rendus par sa fonction `build`.
pub struct Subscriptions {
    subscriber: &'static str,
    database: DatabaseConnection,
    handlers: HashMap<&'static str, Box<dyn Reaction>>,
}

impl Subscriptions {
    /// Prépare les abonnements d'un module, sur sa propre base.
    #[must_use]
    pub fn new(module: &'static str, database: DatabaseConnection) -> Self {
        Self {
            subscriber: module,
            database,
            handlers: HashMap::new(),
        }
    }

    /// Réagit à un type d'événement. Les autres sont ignorés.
    #[must_use]
    pub fn on<E: Event>(mut self, handler: impl Handler<E>) -> Self {
        let reaction = Typed {
            handler,
            event: PhantomData,
        };
        self.handlers.insert(E::NAME, Box::new(reaction));
        self
    }

    async fn process(&self, envelope: &Envelope) -> Result<()> {
        let Some(handler) = self.handlers.get(envelope.name.as_str()) else {
            return Ok(());
        };
        let failed = |error: DbErr| crate::error(&error);
        let transaction = self.database.begin().await.map_err(failed)?;
        // Écrit en premier : deux livraisons simultanées ne peuvent pas agir toutes les deux.
        let receipt = ActiveModel {
            subscriber: Set(self.subscriber.to_owned()),
            event_id: Set(envelope.id.clone()),
            received_at: Set(now()),
        };
        let written = Entity::insert(receipt)
            .exec_without_returning(&transaction)
            .await;
        if let Err(error) = written {
            let is_known = matches!(error.sql_err(), Some(SqlErr::UniqueConstraintViolation(_)));
            return if is_known { Ok(()) } else { Err(failed(error)) };
        }
        handler.react(&envelope.payload, &transaction).await?;
        transaction.commit().await.map_err(failed)
    }
}

impl Subscriber for Subscriptions {
    fn receive<'a>(&'a self, envelope: &'a Envelope) -> Receipt<'a> {
        Box::pin(self.process(envelope))
    }
}

/// Réaction dont le type d'événement est effacé.
#[async_trait]
trait Reaction: Send + Sync {
    async fn react(&self, payload: &str, transaction: &DatabaseTransaction) -> Result<()>;
}

struct Typed<E, H> {
    handler: H,
    event: PhantomData<fn(E)>,
}

#[async_trait]
impl<E: Event, H: Handler<E>> Reaction for Typed<E, H> {
    async fn react(&self, payload: &str, transaction: &DatabaseTransaction) -> Result<()> {
        let event = serde_json::from_str(payload).map_err(|error| {
            tracing::error!("événement {} illisible : {error}", E::NAME);
            Error::new(ErrorKind::Invalid, "événement illisible")
        })?;
        self.handler.handle(event, transaction).await
    }
}
