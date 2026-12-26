//! Lecture des commandes et stockage attendu.

use std::sync::Arc;

use async_trait::async_trait;
use imbolo_runtime::{Error, ErrorKind, Result};

use crate::domain::commande::{Commande, CommandeContent, CommandeSearch};

/// Nombre maximal d'éléments rendus en une fois.
pub const MAXIMUM_PAGE_SIZE: u64 = 100;

/// Stockage attendu par le service.
#[async_trait]
pub trait CommandeRepository: Send + Sync {
    async fn list(
        &self,
        search: &CommandeSearch,
        page: u64,
        size: u64,
    ) -> imbolo_runtime::Result<Vec<Commande>>;
    /// Nombre d'éléments qui répondent aux critères.
    async fn count(&self, search: &CommandeSearch) -> imbolo_runtime::Result<u64>;
    async fn find(&self, id: i64) -> imbolo_runtime::Result<Option<Commande>>;
    async fn find_by_reference(&self, reference: &str) -> imbolo_runtime::Result<Option<Commande>>;
    /// Refuse une référence déjà enregistrée.
    async fn insert(&self, content: CommandeContent) -> imbolo_runtime::Result<Commande>;
}

/// Construit le service sur son stockage.
pub fn service(repository: Arc<dyn CommandeRepository>) -> Arc<CommandeService> {
    Arc::new(CommandeService::new(repository))
}

/// Service de Commande.
pub struct CommandeService {
    repository: Arc<dyn CommandeRepository>,
}

impl CommandeService {
    pub fn new(repository: Arc<dyn CommandeRepository>) -> Self {
        Self { repository }
    }

    /// Rend une page des éléments qui répondent aux critères. La première porte le numéro 0.
    pub async fn list(
        &self,
        search: &CommandeSearch,
        page: u64,
        size: u64,
    ) -> Result<Vec<Commande>> {
        let size = size.clamp(1, MAXIMUM_PAGE_SIZE);
        // La base compte en entiers signés : au-delà, la page est vide.
        if page
            .checked_mul(size)
            .is_none_or(|offset| i64::try_from(offset).is_err())
        {
            return Ok(Vec::new());
        }
        self.repository.list(search, page, size).await
    }

    /// Rend le nombre total d'éléments qui répondent aux critères.
    pub async fn count(&self, search: &CommandeSearch) -> Result<u64> {
        self.repository.count(search).await
    }

    pub async fn find(&self, id: i64) -> Result<Commande> {
        self.repository.find(id).await?.ok_or_else(|| missing(id))
    }
}

fn missing(id: i64) -> Error {
    Error::new(ErrorKind::NotFound, format!("commande {id} introuvable"))
}
