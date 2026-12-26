//! Câblage des modules selon `fw.toml`. Fichier généré par fw, ne pas modifier.

mod administration;

use std::io;
use std::sync::Arc;

use imbolo_data::Kind;
use imbolo_data::migration::Migrator;
use imbolo_runtime::access::{Guard, Routes};
use imbolo_runtime::documentation::Documentation;
use imbolo_runtime::page::Pages;
use imbolo_runtime::page::Site;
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
    let auth = auth::build(
        imbolo_data::open(&Migrator::new("auth", Kind::Sqlite, auth::migrations)).await?,
    );
    let catalogue = catalogue::build(
        imbolo_data::open(&Migrator::new(
            "catalogue",
            Kind::Sqlite,
            catalogue::migrations,
        ))
        .await?,
    );
    let commandes = commandes::build(
        imbolo_data::open(&Migrator::new(
            "commandes",
            Kind::Sqlite,
            commandes::migrations,
        ))
        .await?,
        transactions.clone(),
        Arc::clone(&catalogue.contract),
    );
    let identity: Arc<dyn auth_contract::Auth> = Arc::clone(&auth.contract);
    let journal = Arc::clone(&identity);
    let guard = Guard::new(move |token| {
        let identity = Arc::clone(&identity);
        async move { identity.authenticate(token).await }
    })
    .with_journal(move |author, deed| {
        let journal = Arc::clone(&journal);
        async move { journal.note(author, deed).await }
    });
    let background: Vec<Task> = vec![];
    let routes = Routes::new()
        .merge(interface::routes())
        .nest("/auth", auth.routes)
        .nest("/catalogue", catalogue.routes)
        .nest("/commandes", commandes.routes);
    let documentation =
        Documentation::new(routes.document()).titled("boutique", env!("CARGO_PKG_VERSION"));
    let public = routes.into_router(guard.clone());
    let space = imbolo_admin::router(
        Site::new(public.clone(), &[]),
        "boutique",
        administration::RESOURCES,
        interface::administration::settings(),
        guard,
    );
    let public = public.merge(space);
    Ok(App {
        public,
        relay: None,
        internal: None,
        background,
        documentation,
        pages: Some(Pages {
            error: interface::error,
            sign_in: Some("/auth/pages/connexion"),
        }),
        languages: None,
    })
}
