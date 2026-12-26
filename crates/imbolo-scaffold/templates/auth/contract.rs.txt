//! Contrat du module auth : retrouver la personne connectée et noter ce qu'elle fait.

use async_trait::async_trait;
use imbolo_runtime::Result;
pub use imbolo_runtime::access::Identity;
pub use imbolo_runtime::journal::Deed;

/// Appelé par chaque processus autour de chaque URL protégée.
#[async_trait]
pub trait Auth: Send + Sync {
    /// Rend la personne liée à une session ouverte.
    async fn authenticate(&self, token: String) -> Result<Identity>;

    /// Note une action réussie de ce compte. Le contrôle d'accès l'appelle lui-même.
    async fn note(&self, author: i64, deed: Deed) -> Result<()>;
}
