//! Démarrage d'un processus HTTP.

use std::io;

use axum::Router;
use axum::routing::get;
use tokio::net::TcpListener;
use tokio::signal;

/// Variable qui fixe l'adresse d'écoute.
pub const ADDRESS_VARIABLE: &str = "FW_ADDRESS";
/// Préfixe de la ligne annonçant l'adresse réelle, lue par les outils de test.
pub const READY_PREFIX: &str = "écoute sur http://";

/// Variable qui fixe l'adresse réservée aux autres services.
pub const INTERNAL_ADDRESS_VARIABLE: &str = "FW_INTERNAL_ADDRESS";

/// Routes d'un processus.
pub struct App {
    /// Routes ouvertes aux utilisateurs.
    pub public: Router,
    /// Routes réservées aux autres services, sur une adresse distincte.
    pub internal: Option<Router>,
}

/// Sert l'application jusqu'à une demande d'arrêt.
///
/// Les adresses par défaut sont locales : une exposition publique est un choix explicite.
///
/// # Errors
///
/// Renvoie une erreur si une adresse est indisponible ou si un serveur s'interrompt.
pub async fn serve(app: App) -> io::Result<()> {
    let internal = match app.internal {
        Some(router) => Some((
            bind(INTERNAL_ADDRESS_VARIABLE, "127.0.0.1:3100").await?,
            router,
        )),
        None => None,
    };
    let listener = bind(ADDRESS_VARIABLE, "127.0.0.1:3000").await?;
    println!("{READY_PREFIX}{}", listener.local_addr()?);
    let public = app.public.route("/sante", get(|| async { "ok" }));
    let public = run(listener, public);
    match internal {
        Some((listener, router)) => tokio::try_join!(public, run(listener, router)).map(|_| ()),
        None => public.await,
    }
}

async fn bind(variable: &str, default: &str) -> io::Result<TcpListener> {
    let address = std::env::var(variable).unwrap_or_else(|_| default.to_owned());
    TcpListener::bind(&address).await.map_err(|error| {
        io::Error::new(
            error.kind(),
            format!("{variable} : écoute impossible sur {address} : {error}"),
        )
    })
}

async fn run(listener: TcpListener, router: Router) -> io::Result<()> {
    axum::serve(listener, router)
        .with_graceful_shutdown(stop_requested())
        .await
}

async fn stop_requested() {
    let interrupted = signal::ctrl_c();
    #[cfg(unix)]
    {
        if let Ok(mut terminated) = signal::unix::signal(signal::unix::SignalKind::terminate()) {
            tokio::select! { _ = interrupted => {}, _ = terminated.recv() => {} }
            return;
        }
    }
    let _ = interrupted.await;
}
