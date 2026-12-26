//! Stockage en mémoire, limité au prototype.

use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::{AtomicU64, Ordering};

use async_trait::async_trait;
use imbolo_runtime::Result;
use tokio::sync::Mutex;

use crate::application::Products;
use crate::domain::StockedProduct;

/// Produits présentés à l'ouverture : nom, prix en centimes et stock.
const SHOWCASE: [(&str, u64, u32); 6] = [
    ("Chaise", 8_900, 4),
    ("Lampe", 5_900, 3),
    ("Vase", 3_200, 2),
    ("Tapis", 12_500, 0),
    ("Étagère", 14_900, 1),
    ("Théière", 4_800, 5),
];

#[derive(Default)]
struct State {
    products: BTreeMap<u64, StockedProduct>,
    reservations: HashMap<String, u64>,
}

pub struct MemoryProducts {
    last_id: AtomicU64,
    state: Mutex<State>,
}

impl MemoryProducts {
    /// Boutique déjà garnie.
    pub fn showcase() -> Self {
        let products = (1..).zip(SHOWCASE).map(|(id, (name, price_cents, stock))| {
            let product = StockedProduct::new(id, name.to_owned(), price_cents, stock);
            (id, product)
        });
        let products: BTreeMap<_, _> = products.collect();
        Self {
            last_id: AtomicU64::new(products.len() as u64),
            state: Mutex::new(State {
                products,
                ..State::default()
            }),
        }
    }
}

#[async_trait]
impl Products for MemoryProducts {
    async fn next_id(&self) -> Result<u64> {
        Ok(self.last_id.fetch_add(1, Ordering::Relaxed) + 1)
    }

    async fn get(&self, id: u64) -> Result<Option<StockedProduct>> {
        Ok(self.state.lock().await.products.get(&id).cloned())
    }

    async fn with_reservation(&self, key: &str) -> Result<Option<StockedProduct>> {
        let state = self.state.lock().await;
        Ok(state
            .reservations
            .get(key)
            .and_then(|id| state.products.get(id))
            .cloned())
    }

    async fn save(&self, product: StockedProduct, reservation: Option<&str>) -> Result<()> {
        let mut state = self.state.lock().await;
        if let Some(key) = reservation {
            state.reservations.insert(key.to_owned(), product.id);
        }
        state.products.insert(product.id, product);
        Ok(())
    }

    async fn list(&self) -> Result<Vec<StockedProduct>> {
        Ok(self.state.lock().await.products.values().cloned().collect())
    }
}
