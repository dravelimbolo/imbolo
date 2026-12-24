//! Cas d'usage des commandes.

use std::sync::Arc;

use async_trait::async_trait;
use catalogue_contract::Catalogue;
use imbolo_runtime::transaction::Transactions;
use imbolo_runtime::{Error, ErrorKind, Result};

use crate::domain::Order;

/// Stockage des commandes.
#[async_trait]
pub trait Orders: Send + Sync {
    /// Enregistre la commande, ou échoue si sa référence existe déjà.
    async fn insert(&self, order: Order) -> Result<()>;
    async fn get(&self, reference: &str) -> Result<Option<Order>>;
}

/// Service du module.
pub struct OrderService {
    orders: Arc<dyn Orders>,
    catalogue: Arc<dyn Catalogue>,
    transactions: Transactions,
}

impl OrderService {
    pub fn new(
        orders: Arc<dyn Orders>,
        catalogue: Arc<dyn Catalogue>,
        transactions: Transactions,
    ) -> Self {
        Self {
            orders,
            catalogue,
            transactions,
        }
    }

    /// Réserve le stock et enregistre la commande, ou ne fait ni l'un ni l'autre.
    pub async fn place(&self, reference: String, product_id: u64, quantity: u32) -> Result<Order> {
        if reference.trim().is_empty() {
            return Err(Error::new(
                ErrorKind::Invalid,
                "la référence est obligatoire",
            ));
        }
        let mut transaction = self
            .transactions
            .begin_shared("passer_commande", &["catalogue"])
            .await;
        let key = transaction.key("reservation");
        let (catalogue, released) = (Arc::clone(&self.catalogue), key.clone());
        transaction.on_rollback(move || {
            let (catalogue, key) = (Arc::clone(&catalogue), released.clone());
            async move { catalogue.release(key).await }
        });
        let outcome = self
            .reserve_and_insert(key, reference, product_id, quantity)
            .await;
        transaction.finish(outcome).await
    }

    async fn reserve_and_insert(
        &self,
        key: String,
        reference: String,
        product_id: u64,
        quantity: u32,
    ) -> Result<Order> {
        let product = self.catalogue.find(product_id).await?;
        self.catalogue.reserve(key, product_id, quantity).await?;
        let order =
            Order::new(reference, product_id, quantity, product.price_cents).ok_or_else(|| {
                Error::new(ErrorKind::Invalid, "le total de la commande est trop élevé")
            })?;
        self.orders.insert(order.clone()).await?;
        Ok(order)
    }

    pub async fn find(&self, reference: &str) -> Result<Order> {
        let missing = || {
            Error::new(
                ErrorKind::NotFound,
                format!("commande {reference} introuvable"),
            )
        };
        self.orders.get(reference).await?.ok_or_else(missing)
    }
}
