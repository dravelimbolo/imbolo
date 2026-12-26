//! Contrat du module auth : retrouver la personne connectée.

use async_trait::async_trait;
use imbolo_runtime::Result;
pub use imbolo_runtime::access::Identity;

/// Appelé par chaque processus avant d'exécuter une URL protégée.
#[async_trait]
pub trait Auth: Send + Sync {
    /// Rend la personne liée à une session ouverte.
    async fn authenticate(&self, token: String) -> Result<Identity>;
}
