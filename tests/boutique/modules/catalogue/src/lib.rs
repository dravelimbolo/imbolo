//! Module catalogue : produits et stock.

mod adapters;
mod application;
mod domain;

use std::sync::Arc;

use catalogue_contract::Catalogue;
use imbolo_runtime::access::Routes;

/// Ce que le module fournit au câblage.
pub struct Module {
    pub routes: Routes,
    pub contract: Arc<dyn Catalogue>,
}

/// Assemble le module.
#[must_use]
pub fn build() -> Module {
    let repository = adapters::memory::MemoryProducts::showcase();
    let service = Arc::new(application::CatalogueService::new(Arc::new(repository)));
    Module {
        routes: adapters::http::routes(Arc::clone(&service))
            .merge(adapters::pages::routes(Arc::clone(&service))),
        contract: service,
    }
}
