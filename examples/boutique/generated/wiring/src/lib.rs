//! Câblage des modules selon `fw.toml`. Fichier généré par fw, ne pas modifier.

use std::io;
use std::sync::Arc;

use axum::Router;
use fw_runtime::server::App;
use fw_runtime::transaction::Transactions;

/// Assemble l'application.
///
/// # Errors
///
/// Renvoie une erreur si la configuration des services est incomplète.
#[allow(clippy::unused_async)]
pub async fn application() -> io::Result<App> {
    let transactions = Transactions::local();
    let catalogue = catalogue::build();
    let commandes = commandes::build(transactions.clone(), Arc::clone(&catalogue.contract));
    let public = Router::new()
        .nest("/catalogue", catalogue.router)
        .nest("/commandes", commandes.router);
    Ok(App {
        public,
        internal: None,
    })
}
