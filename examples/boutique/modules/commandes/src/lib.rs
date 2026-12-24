//! Module commandes : passage et consultation des commandes.

mod adapters;
mod application;
mod domain;

use std::sync::Arc;

use catalogue_contract::Catalogue;
use imbolo_runtime::access::Routes;
use imbolo_runtime::transaction::Transactions;

/// Ce que le module fournit au câblage.
pub struct Module {
    pub routes: Routes,
}

/// Assemble le module à partir des contrats dont il dépend.
#[must_use]
pub fn build(transactions: Transactions, catalogue: Arc<dyn Catalogue>) -> Module {
    let orders = Arc::new(adapters::memory::MemoryOrders::default());
    let service = application::OrderService::new(orders, Arc::clone(&catalogue), transactions);
    let service = Arc::new(service);
    Module {
        routes: adapters::http::routes(Arc::clone(&service))
            .merge(adapters::pages::routes(service, catalogue)),
    }
}
