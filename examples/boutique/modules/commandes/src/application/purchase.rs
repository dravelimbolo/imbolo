//! Passage d'une commande : le stock et la commande suivent ensemble, ou rien ne change.

use std::sync::Arc;

use catalogue_contract::Catalogue;
use imbolo_runtime::time::Instant;
use imbolo_runtime::transaction::Transactions;
use imbolo_runtime::{Error, ErrorKind, Result};

use super::commande::CommandeRepository;
use crate::domain::commande::{Commande, CommandeContent};

/// Demande d'un client. Le prix n'y figure pas : le catalogue le connaît.
#[derive(Debug, Clone)]
pub struct Purchase {
    /// Choisie par le client. Elle reste unique.
    pub reference: String,
    pub product_id: i64,
    pub quantity: i64,
}

/// Service des achats.
pub struct PurchaseService {
    orders: Arc<dyn CommandeRepository>,
    catalogue: Arc<dyn Catalogue>,
    transactions: Transactions,
}

impl PurchaseService {
    pub fn new(
        orders: Arc<dyn CommandeRepository>,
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
    pub async fn place(&self, purchase: Purchase) -> Result<Commande> {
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
        let outcome = self.reserve_and_insert(key, purchase).await;
        transaction.finish(outcome).await
    }

    async fn reserve_and_insert(&self, key: String, purchase: Purchase) -> Result<Commande> {
        let Purchase {
            reference,
            product_id,
            quantity,
        } = purchase;
        let product = self.catalogue.find(product_id).await?;
        let total = product.price.checked_mul(quantity).ok_or_else(|| {
            let message = "le total de la commande est trop élevé";
            Error::new(ErrorKind::Invalid, message)
        })?;
        let content = CommandeContent {
            reference,
            produit: product_id,
            article: product.name,
            quantite: quantity,
            total,
            passee_le: Instant::now(),
        };
        let errors = content.errors();
        if !errors.is_empty() {
            return Err(Error::invalid_fields(errors));
        }
        self.catalogue.reserve(key, product_id, quantity).await?;
        self.orders.insert(content).await
    }

    pub async fn find(&self, reference: &str) -> Result<Commande> {
        let found = self.orders.find_by_reference(reference).await?;
        found.ok_or_else(|| {
            let message = format!("commande {reference} introuvable");
            Error::new(ErrorKind::NotFound, message)
        })
    }
}
