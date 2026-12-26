//! Démarrage d'un processus HTTP.

mod connection;

use std::future::Future;
use std::io;
use std::net::SocketAddr;
use std::pin::Pin;
use std::time::Duration;

use axum::Router;
use axum::routing::get;
use axum::serve::Listener;
use tokio::net::TcpListener;
use tokio::signal;
use tokio::task::JoinSet;
use tracing::Level;

use crate::documentation::{self, Documentation};
use crate::language::Languages;
use crate::metrics::{METRICS_ADDRESS_VARIABLE, Metrics};
use crate::page::Pages;
use crate::protection::{self, Door, Limits};

/// Variable qui fixe l'adresse d'écoute.
pub const ADDRESS_VARIABLE: &str = "FW_ADDRESS";
/// Variable qui fixe l'adresse de la sonde d'un service, en clair et sans autre route.
pub const HEALTH_ADDRESS_VARIABLE: &str = "FW_HEALTH_ADDRESS";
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
    /// Seul processus admis sur les routes publiques d'un service, qu'il relaie.
    pub relay: Option<&'static str>,
    /// Routes réservées aux autres processus, sur une adresse distincte.
    pub internal: Option<Internal>,
    /// Tâches de fond, comme la livraison des événements. Elles s'arrêtent avec le serveur.
    pub background: Vec<Task>,
    /// Description des URL, publiée en développement ou sur demande.
    pub documentation: Documentation,
    /// Présentation des erreurs dans un navigateur. `None` les laisse en JSON.
    pub pages: Option<Pages>,
    /// Langues du projet. `None` garde les phrases écrites dans le code.
    pub languages: Option<Languages>,
}

/// Routes qu'appellent les autres processus.
pub struct Internal {
    /// Contrats et événements.
    pub router: Router,
    /// Processus admis, d'après `fw.toml`.
    pub callers: &'static [&'static str],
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
    let mut servers = JoinSet::new();
    let metrics = std::env::var_os(METRICS_ADDRESS_VARIABLE).map(|_| Metrics::default());
    let watch = |router| match &metrics {
        Some(metrics) => metrics.watch(router),
        None => router,
    };
    if let Some(Internal { router, callers }) = app.internal {
        let listener = bind(INTERNAL_ADDRESS_VARIABLE, "127.0.0.1:3100").await?;
        servers.spawn(run_reserved(
            listener,
            callers,
            watch(protection::internal(router, &limits)),
            limits.patience,
        )?);
    }
    let listener = bind(ADDRESS_VARIABLE, "127.0.0.1:3000").await?;
    let address = listener.local_addr()?;
    let public = if documentation::is_enabled() {
        app.public.merge(app.documentation.router())
    } else {
        app.public
    };
    let public = watch(protection::public(
        public,
        &limits,
        app.pages,
        app.languages,
    )?);
    if let Some(metrics) = metrics.clone() {
        let listener = bind(METRICS_ADDRESS_VARIABLE, "").await?;
        servers.spawn(run(listener, metrics.router(), None, limits.patience));
    }
    // La sonde reste disponible quand un client atteint sa limite.
    let health = Router::new()
        .route("/sante", get(|| async { "ok" }))
        .route(documentation::HEALTH_PATH, get(|| async { "ok" }));
    let public = health.clone().fallback_service(public);
    if let Some(relay) = app.relay {
        let probe = bind(HEALTH_ADDRESS_VARIABLE, "127.0.0.1:3001").await?;
        servers.spawn(run_reserved(listener, &[relay], public, limits.patience)?);
        servers.spawn(run(probe, health, None, limits.patience));
        println!("écoute sur https://{address}");
    } else {
        let door = Door::from_env(&limits)?;
        servers.spawn(run(listener, public, Some(door), limits.patience));
        println!("{READY_PREFIX}{address}");
    }
    // Abandonner cet ensemble, à la fin de la fonction, arrête les tâches.
    let _background: JoinSet<()> = app.background.into_iter().collect();
    while let Some(ended) = servers.join_next().await {
        ended.map_err(io::Error::other)??;
    }
    Ok(())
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

/// Écoute seulement les processus nommés, par une connexion chiffrée.
#[cfg(feature = "remote")]
fn run_reserved(
    listener: TcpListener,
    callers: &[&'static str],
    router: Router,
    patience: Duration,
) -> io::Result<impl Future<Output = io::Result<()>> + use<>> {
    use crate::tls::{Identity, TlsListener};
    let listener = TlsListener::new(listener, Identity::from_env()?, callers)?;
    Ok(run(listener, router, None, patience))
}

#[cfg(not(feature = "remote"))]
fn run_reserved(
    _: TcpListener,
    _: &[&'static str],
    _: Router,
    _: Duration,
) -> io::Result<std::future::Ready<io::Result<()>>> {
    Err(io::Error::other(
        "la fonctionnalité remote de imbolo-runtime est nécessaire pour plusieurs processus",
    ))
}

async fn run(
    listener: impl Listener<Addr = SocketAddr>,
    router: Router,
    door: Option<Door>,
    patience: Duration,
) -> io::Result<()> {
    connection::run(listener, router, door, patience, stop_requested()).await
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
