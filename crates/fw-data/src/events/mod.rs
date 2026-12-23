//! Événements enregistrés avec les données, puis livrés aux modules abonnés.
//!
//! Chaque événement est livré au moins une fois, sans ordre garanti. Un reçu,
//! écrit dans la même transaction que l'effet, empêche d'agir deux fois.

mod inbox;
mod migration;
mod outbox;
mod relay;
mod tables;

pub use inbox::{Handler, Subscriptions};
pub(crate) use migration::EventMigrator;
pub use outbox::Events;
pub use relay::Relay;

use std::time::{SystemTime, UNIX_EPOCH};

/// Millisecondes depuis 1970.
fn now() -> i64 {
    let elapsed = SystemTime::now().duration_since(UNIX_EPOCH);
    elapsed.map_or(0, |time| {
        i64::try_from(time.as_millis()).unwrap_or(i64::MAX)
    })
}
