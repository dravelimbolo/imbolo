//! Câblage des modules selon `fw.toml`. Fichier généré par fw, ne pas modifier.

use std::io;
use std::sync::Arc;

use imbolo_runtime::access::{Guard, Routes};
use imbolo_runtime::documentation::Documentation;
use imbolo_runtime::page::Pages;
use imbolo_runtime::server::{App, Task};
use imbolo_runtime::transaction::Transactions;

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
    let guard = Guard::closed();
    let background: Vec<Task> = vec![];
    let routes = Routes::new()
        .merge(interface::routes())
        .nest("/catalogue", catalogue.routes)
        .nest("/commandes", commandes.routes);
    let documentation =
        Documentation::new(routes.document()).titled("boutique", env!("CARGO_PKG_VERSION"));
    let public = routes.into_router(guard);
    Ok(App {
        public,
        relay: None,
        internal: None,
        background,
        documentation,
        pages: Some(Pages {
            error: interface::error,
            sign_in: None,
        }),
        languages: None,
    })
}
