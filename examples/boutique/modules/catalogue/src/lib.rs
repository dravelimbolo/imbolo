//! Module catalogue : catégories, étiquettes, produits et stock.

mod adapters;
mod application;
pub mod demo;
mod domain;
mod resources;

use std::sync::Arc;

use catalogue_contract::Catalogue;
use imbolo_data::migration::Migrations;
use imbolo_data::sea_orm::DatabaseConnection;
use imbolo_runtime::access::Routes;

use adapters::persistence::reservation;
use application::reservation::StockService;

/// Ce que le module fournit au câblage.
pub struct Module {
    pub routes: Routes,
    pub contract: Arc<dyn Catalogue>,
}

/// Assemble le module.
#[must_use]
pub fn build(database: DatabaseConnection) -> Module {
    Module {
        routes: resources::routes(&database),
        contract: Arc::new(StockService::new(reservation::repository(database))),
    }
}

/// Migrations du module, dans leur ordre d'application.
#[must_use]
pub fn migrations() -> Migrations {
    let mut migrations = resources::migrations();
    migrations.extend(reservation::migrations());
    migrations
}
