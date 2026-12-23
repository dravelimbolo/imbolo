//! Module catalogue : produits et stock.

mod adapters;
mod application;
mod domain;

use std::sync::Arc;

use axum::Router;
use catalogue_contract::Catalogue;

/// Ce que le module fournit au câblage.
pub struct Module {
    pub router: Router,
    pub contract: Arc<dyn Catalogue>,
}

/// Assemble le module.
#[must_use]
pub fn build() -> Module {
    let repository = adapters::memory::MemoryProducts::default();
    let service = Arc::new(application::CatalogueService::new(Arc::new(repository)));
    Module {
        router: adapters::http::router(Arc::clone(&service)),
        contract: service,
    }
}
