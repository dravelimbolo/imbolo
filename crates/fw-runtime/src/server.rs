//! Démarrage d'un processus HTTP.

use std::future::Future;
use std::io;
use std::net::SocketAddr;
use std::pin::Pin;

use axum::Router;
use axum::routing::get;
use tokio::net::TcpListener;
use tokio::signal;
use tokio::task::JoinSet;
use tracing::Level;

use crate::documentation::{self, Documentation};
use crate::protection::{self, Limits};

/// Variable qui fixe l'adresse d'écoute.
pub const ADDRESS_VARIABLE: &str = "FW_ADDRESS";
/// Préfixe de la ligne annonçant l'adresse réelle, lue par les outils de test.
pub const READY_PREFIX: &str = "écoute sur http://";

/// Variable qui fixe l'adresse réservée aux autres services.
pub const INTERNAL_ADDRESS_VARIABLE: &str = "FW_INTERNAL_ADDRESS";

/// Tâche sans fin, que l'arrêt du processus peut interrompre à tout moment.
pub type Task = Pin<Box<dyn Future<Output = ()> + Send>>;

/// Routes et tâches d'un processus.
pub struct App {
    /// Routes ouvertes aux utilisateurs.
    pub public: Router,
    /// Routes réservées aux autres services, sur une adresse distincte.
    pub internal: Option<Router>,
    /// Tâches de fond, comme la livraison des événements. Elles s'arrêtent avec le serveur.
    pub background: Vec<Task>,
    /// Description des URL, publiée en développement ou sur demande.
    pub documentation: Documentation,
}

/// Niveau du journal : `error`, `warn`, `info`, `debug` ou `trace`.
pub const LOG_VARIABLE: &str = "FW_LOG";

/// Sert l'application jusqu'à une demande d'arrêt.
///
/// Les adresses par défaut sont locales : une exposition publique est un choix explicite.
///
/// # Errors
///
/// Renvoie une erreur si un réglage est invalide, si une adresse est indisponible ou si un serveur s'interrompt.
pub async fn serve(app: App) -> io::Result<()> {
    start_log()?;
    let limits = Limits::from_env()?;
    let internal = match app.internal {
        Some(router) => Some((
            bind(INTERNAL_ADDRESS_VARIABLE, "127.0.0.1:3100").await?,
            protection::internal(router, &limits),
        )),
        None => None,
    };
    let listener = bind(ADDRESS_VARIABLE, "127.0.0.1:3000").await?;
    println!("{READY_PREFIX}{}", listener.local_addr()?);
    // La sonde reste disponible quand un client atteint sa limite.
    let public = if documentation::is_enabled() {
        app.public.merge(app.documentation.router())
    } else {
        app.public
    };
    let public = protection::public(public, &limits)?;
    let public = Router::new()
        .route("/sante", get(|| async { "ok" }))
        .fallback_service(public);
    // Abandonner cet ensemble, à la fin de la fonction, arrête les tâches.
    let _background: JoinSet<()> = app.background.into_iter().collect();
    let public = run(listener, public);
    match internal {
        Some((listener, router)) => tokio::try_join!(public, run(listener, router)).map(|_| ()),
        None => public.await,
    }
}

/// Le journal va sur la sortie d'erreur. Un journal déjà installé est conservé.
fn start_log() -> io::Result<()> {
    let level = match std::env::var(LOG_VARIABLE) {
        Ok(text) => text
            .parse()
            .map_err(|_| io::Error::other(format!("{LOG_VARIABLE} : niveau inconnu")))?,
        Err(_) => Level::INFO,
    };
    let _ = tracing_subscriber::fmt()
        .with_max_level(level)
        .with_writer(io::stderr)
        .try_init();
    Ok(())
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
    let service = router.into_make_service_with_connect_info::<SocketAddr>();
    axum::serve(listener, service)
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
