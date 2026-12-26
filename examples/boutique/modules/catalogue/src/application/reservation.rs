//! Réservation du stock, offerte aux autres modules par le contrat.

use std::sync::Arc;

use async_trait::async_trait;
use catalogue_contract::{Catalogue, Product};
use imbolo_runtime::{Error, ErrorKind, Result};

/// Réponse du stockage à une demande de réservation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reservation {
    Reserved,
    /// Il ne reste que cette quantité.
    Short(i64),
    /// La vente du produit est en pause.
    Paused,
    /// La clé a déjà été annulée.
    Released,
    Missing,
}

/// Stockage du stock et des réservations. Chaque opération est faite en entier, ou pas du tout.
#[async_trait]
pub trait StockRepository: Send + Sync {
    async fn find(&self, product_id: i64) -> Result<Option<Product>>;
    async fn reserve(&self, key: &str, product_id: i64, quantity: i64) -> Result<Reservation>;
    /// Rend le stock une seule fois et garde la clé comme annulée.
    async fn release(&self, key: &str) -> Result<()>;
}

/// Service donné aux autres modules.
pub struct StockService {
    repository: Arc<dyn StockRepository>,
}

impl StockService {
    pub fn new(repository: Arc<dyn StockRepository>) -> Self {
        Self { repository }
    }
}

#[async_trait]
impl Catalogue for StockService {
    async fn find(&self, product_id: i64) -> Result<Product> {
        let found = self.repository.find(product_id).await?;
        found.ok_or_else(|| missing(product_id))
    }

    async fn reserve(&self, key: String, product_id: i64, quantity: i64) -> Result<()> {
        if quantity < 1 {
            let message = "la quantité doit être supérieure à zéro";
            return Err(Error::new(ErrorKind::Invalid, message));
        }
        match self.repository.reserve(&key, product_id, quantity).await? {
            Reservation::Reserved => Ok(()),
            Reservation::Short(left) => {
                Err(conflict(format!("stock insuffisant : {left} disponible")))
            }
            Reservation::Paused => Err(conflict("la vente de ce produit est en pause")),
            Reservation::Released => Err(conflict("cette réservation a déjà été annulée")),
            Reservation::Missing => Err(missing(product_id)),
        }
    }

    async fn release(&self, key: String) -> Result<()> {
        self.repository.release(&key).await
    }
}

fn missing(product_id: i64) -> Error {
    let message = format!("produit {product_id} introuvable");
    Error::new(ErrorKind::NotFound, message)
}

fn conflict(message: impl Into<String>) -> Error {
    Error::new(ErrorKind::Conflict, message)
}
