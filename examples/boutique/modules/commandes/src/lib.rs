//! Module commandes : achats des clients et lecture par le personnel.

mod adapters;
mod application;
mod domain;
mod resources;

use std::sync::Arc;

use catalogue_contract::Catalogue;
use imbolo_data::migration::Migrations;
use imbolo_data::sea_orm::DatabaseConnection;
use imbolo_runtime::access::Routes;
use imbolo_runtime::transaction::Transactions;

use adapters::http::{purchase, purchase_pages};
use adapters::persistence::commande;
use application::purchase::PurchaseService;

/// Ce que le module fournit au câblage.
pub struct Module {
    pub routes: Routes,
}

/// Assemble le module à partir des contrats dont il dépend.
#[must_use]
pub fn build(
    database: DatabaseConnection,
    transactions: Transactions,
    catalogue: Arc<dyn Catalogue>,
) -> Module {
    let orders = commande::repository(database.clone());
    let purchases = PurchaseService::new(orders, Arc::clone(&catalogue), transactions);
    let purchases = Arc::new(purchases);
    Module {
        routes: resources::routes(&database)
            .nest(purchase::PATH, purchase::routes(Arc::clone(&purchases)))
            .nest(
                purchase_pages::PATH,
                purchase_pages::routes(purchases, catalogue),
            ),
    }
}

/// Migrations du module, dans leur ordre d'application.
#[must_use]
pub fn migrations() -> Migrations {
    resources::migrations()
}
