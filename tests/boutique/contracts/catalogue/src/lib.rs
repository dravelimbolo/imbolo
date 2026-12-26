//! Contrat du module catalogue, seul élément visible des autres modules.

use async_trait::async_trait;
use imbolo_runtime::Result;
use serde::{Deserialize, Serialize};

/// Produit tel que les autres modules le voient.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Product {
    pub id: u64,
    pub name: String,
    pub price_cents: u64,
    pub stock: u32,
}

/// Opérations offertes aux autres modules.
#[async_trait]
pub trait Catalogue: Send + Sync {
    /// Trouve un produit.
    async fn find(&self, product_id: u64) -> Result<Product>;

    /// Réserve du stock. Répéter l'appel avec la même clé ne réserve qu'une fois.
    async fn reserve(&self, key: String, product_id: u64, quantity: u32) -> Result<()>;

    /// Annule une réservation. Une clé annulée ne peut plus réserver.
    async fn release(&self, key: String) -> Result<()>;
}
