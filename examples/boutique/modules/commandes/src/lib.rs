//! Module commandes : passage et consultation des commandes.

mod adapters;
mod application;
mod domain;

use std::sync::Arc;

use axum::Router;
use catalogue_contract::Catalogue;
use fw_runtime::transaction::Transactions;

/// Ce que le module fournit au câblage.
pub struct Module {
    pub router: Router,
}

/// Assemble le module à partir des contrats dont il dépend.
#[must_use]
pub fn build(transactions: Transactions, catalogue: Arc<dyn Catalogue>) -> Module {
    let orders = Arc::new(adapters::memory::MemoryOrders::default());
    let service = application::OrderService::new(orders, catalogue, transactions);
    Module {
        router: adapters::http::router(Arc::new(service)),
    }
}
