//! Contrat du module catalogue, seul élément visible des autres modules.

use async_trait::async_trait;
use imbolo_runtime::Result;
use imbolo_runtime::decimal::Decimal;
use serde::{Deserialize, Serialize};

/// Produit tel que les autres modules le voient.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Product {
    pub id: i64,
    pub name: String,
    pub price: Decimal<2>,
    pub stock: i64,
    /// Faux pendant une pause de la vente.
    pub is_on_sale: bool,
}

/// Opérations offertes aux autres modules.
#[async_trait]
pub trait Catalogue: Send + Sync {
    /// Trouve un produit.
    async fn find(&self, product_id: i64) -> Result<Product>;

    /// Réserve du stock. Répéter l'appel avec la même clé ne réserve qu'une fois.
    async fn reserve(&self, key: String, product_id: i64, quantity: i64) -> Result<()>;

    /// Annule une réservation. Une clé annulée ne peut plus réserver.
    async fn release(&self, key: String) -> Result<()>;
}
