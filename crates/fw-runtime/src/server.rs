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

/// Sert le routeur jusqu'à une demande d'arrêt.
///
/// L'adresse par défaut est locale : une exposition publique est un choix explicite.
///
/// # Errors
///
/// Renvoie une erreur si l'adresse est indisponible ou si le serveur s'interrompt.
pub async fn serve(router: Router) -> io::Result<()> {
    let address = std::env::var(ADDRESS_VARIABLE).unwrap_or_else(|_| "127.0.0.1:3000".to_owned());
    let listener = TcpListener::bind(address).await?;
    println!("{READY_PREFIX}{}", listener.local_addr()?);
    let router = router.route("/sante", get(|| async { "ok" }));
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
