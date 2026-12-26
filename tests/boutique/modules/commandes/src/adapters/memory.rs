//! Stockage en mémoire, limité au prototype.

use std::collections::BTreeMap;
use std::collections::btree_map::Entry;

use async_trait::async_trait;
use imbolo_runtime::{Error, ErrorKind, Result};
use tokio::sync::Mutex;

use crate::application::Orders;
use crate::domain::Order;

#[derive(Default)]
pub struct MemoryOrders {
    orders: Mutex<BTreeMap<String, Order>>,
}

#[async_trait]
impl Orders for MemoryOrders {
    async fn insert(&self, order: Order) -> Result<()> {
        match self.orders.lock().await.entry(order.reference.clone()) {
            Entry::Occupied(_) => Err(Error::new(
                ErrorKind::Conflict,
                format!("la référence {} existe déjà", order.reference),
            )),
            Entry::Vacant(slot) => {
                slot.insert(order);
                Ok(())
            }
        }
    }

    async fn get(&self, reference: &str) -> Result<Option<Order>> {
        Ok(self.orders.lock().await.get(reference).cloned())
    }
}
