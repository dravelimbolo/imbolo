//! Câblage des modules selon `fw.toml`. Fichier généré, ne pas modifier.

use axum::Router;
use fw_runtime::transaction::Transactions;

pub fn router() -> Router {
    let transactions = Transactions::local();
    let catalogue = catalogue::build();
    let commandes = commandes::build(transactions, catalogue.contract);
    Router::new()
        .nest("/catalogue", catalogue.router)
        .nest("/commandes", commandes.router)
}
