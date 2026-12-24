//! Événements échangés entre modules.

use std::future::Future;
use std::pin::Pin;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::Result;

/// Fait qui s'est produit, décrit dans la crate de contrat du module émetteur.
///
/// Le nom est enregistré avec chaque événement : le changer perdrait ceux qui
/// attendent leur livraison.
pub trait Event: Serialize + DeserializeOwned + Send + Sync + 'static {
    /// Nom stable, par exemple `commandes.passee`.
    const NAME: &'static str;
}

/// Événement en route vers un abonné.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Envelope {
    /// Identifiant unique, le même à chaque nouvelle livraison.
    pub id: String,
    /// Nom de l'événement.
    pub name: String,
    /// Contenu, en JSON.
    pub payload: String,
}

/// Réponse d'un abonné.
pub type Receipt<'a> = Pin<Box<dyn Future<Output = Result<()>> + Send + 'a>>;

/// Module abonné, dans ce processus ou dans un autre.
pub trait Subscriber: Send + Sync {
    /// Reçoit un événement. Un même événement peut arriver plusieurs fois.
    fn receive<'a>(&'a self, envelope: &'a Envelope) -> Receipt<'a>;
}
