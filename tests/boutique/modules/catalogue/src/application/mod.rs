//! Cas d'usage du catalogue.

use std::collections::HashSet;
use std::sync::Arc;

use async_trait::async_trait;
use catalogue_contract::{Catalogue, Product};
use imbolo_runtime::{Error, ErrorKind, Result};
use tokio::sync::Mutex;

use crate::domain::{StockError, StockedProduct};

/// Stockage des produits.
#[async_trait]
pub trait Products: Send + Sync {
    async fn next_id(&self) -> Result<u64>;
    async fn get(&self, id: u64) -> Result<Option<StockedProduct>>;
    async fn with_reservation(&self, key: &str) -> Result<Option<StockedProduct>>;
    async fn save(&self, product: StockedProduct, reservation: Option<&str>) -> Result<()>;
    async fn list(&self) -> Result<Vec<StockedProduct>>;
}

/// Service du module.
pub struct CatalogueService {
    products: Arc<dyn Products>,
    /// Sérialise les écritures ; retient les clés annulées avant leur réservation.
    writes: Mutex<HashSet<String>>,
}

impl CatalogueService {
    pub fn new(products: Arc<dyn Products>) -> Self {
        Self {
            products,
            writes: Mutex::default(),
        }
    }

    pub async fn create(&self, name: String, price_cents: u64, stock: u32) -> Result<Product> {
        if name.trim().is_empty() {
            return Err(Error::new(
                ErrorKind::Invalid,
                "le nom du produit est obligatoire",
            ));
        }
        let id = self.products.next_id().await?;
        let product = StockedProduct::new(id, name, price_cents, stock);
        self.products.save(product.clone(), None).await?;
        Ok(view(product))
    }

    pub async fn list(&self) -> Result<Vec<Product>> {
        Ok(self.products.list().await?.into_iter().map(view).collect())
    }

    async fn load(&self, id: u64) -> Result<StockedProduct> {
        let missing = || Error::new(ErrorKind::NotFound, format!("produit {id} introuvable"));
        self.products.get(id).await?.ok_or_else(missing)
    }
}

#[async_trait]
impl Catalogue for CatalogueService {
    async fn find(&self, product_id: u64) -> Result<Product> {
        self.load(product_id).await.map(view)
    }

    async fn reserve(&self, key: String, product_id: u64, quantity: u32) -> Result<()> {
        let released = self.writes.lock().await;
        if released.contains(&key) {
            return Err(refusal(&StockError::ReservationReleased));
        }
        let mut product = self.load(product_id).await?;
        product
            .reserve(&key, quantity)
            .map_err(|error| refusal(&error))?;
        self.products.save(product, Some(&key)).await
    }

    async fn release(&self, key: String) -> Result<()> {
        let mut released = self.writes.lock().await;
        if let Some(mut product) = self.products.with_reservation(&key).await? {
            product.release(&key);
            self.products.save(product, None).await?;
        }
        released.insert(key);
        Ok(())
    }
}

fn view(product: StockedProduct) -> Product {
    let StockedProduct {
        id,
        name,
        price_cents,
        stock,
        ..
    } = product;
    Product {
        id,
        name,
        price_cents,
        stock,
    }
}

fn refusal(error: &StockError) -> Error {
    match error {
        StockError::ZeroQuantity => Error::new(
            ErrorKind::Invalid,
            "la quantité doit être supérieure à zéro",
        ),
        StockError::Insufficient { available } => Error::new(
            ErrorKind::Conflict,
            format!("stock insuffisant : {available} disponible"),
        ),
        StockError::ReservationReleased => {
            Error::new(ErrorKind::Conflict, "cette réservation a déjà été annulée")
        }
    }
}
