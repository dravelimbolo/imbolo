//! Protections actives dans tous les processus, sans réglage.

mod client;
mod headers;
mod limits;
mod origin;
mod places;
mod sockets;

use std::io;
use std::time::{Duration, Instant};

use axum::extract::{DefaultBodyLimit, Request, State};
use axum::http::StatusCode;
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::{Extension, Router};
use tower_http::catch_panic::CatchPanicLayer;

pub use client::Client;
use client::Origins;
#[cfg(feature = "remote")]
pub(crate) use client::{CLIENT_HEADER, RELAY_HEADER};
pub(crate) use headers::CONTENT_POLICY;
pub use limits::Limits;
use limits::Rate;
use origin::TrustedOrigins;
use places::Places;

use crate::language::{self, Languages};
use crate::page::{self, Pages};
use crate::{Error, ErrorKind};

/// Vrai pendant le développement et les tests, où HTTPS est absent.
pub const DEVELOPMENT_VARIABLE: &str = "FW_DEVELOPMENT";

/// Indique si l'application tourne sur le poste du développeur.
#[must_use]
pub fn is_development() -> bool {
    std::env::var(DEVELOPMENT_VARIABLE).is_ok_and(|value| value == "1")
}

pub(crate) use client::Door;
pub(crate) use places::Place;
pub(crate) use sockets::Connections;
#[cfg(feature = "remote")]
pub(crate) use sockets::is_socket;

/// Protège les routes ouvertes aux utilisateurs.
pub(crate) fn public(
    router: Router,
    limits: &Limits,
    pages: Option<Pages>,
    languages: Option<Languages>,
) -> io::Result<Router> {
    let origins = Origins::from_env()?;
    let trusted = TrustedOrigins::from_env()?;
    Ok(protect(router, limits, origins, trusted, pages, languages))
}

fn protect(
    router: Router,
    limits: &Limits,
    origins: Origins,
    trusted: TrustedOrigins,
    pages: Option<Pages>,
    languages: Option<Languages>,
) -> Router {
    let cors = trusted.cors();
    let busy = Places::new(limits.requests, limits.requests_per_client);
    let mut router = bounded(router, limits)
        .layer(middleware::from_fn_with_state(busy, limits::check_places))
        .layer(Extension(Connections::new(limits)))
        .layer(middleware::from_fn_with_state(trusted, origin::check));
    if let Some(rate) = Rate::new(limits.requests_per_second) {
        rate.forget_idle_clients();
        router = router.layer(middleware::from_fn_with_state(rate, limits::check_rate));
    }
    // Après tous les refus, et avant la page qui les présente.
    if languages.is_some() {
        router = router.layer(middleware::from_fn(language::translate));
    }
    if let Some(pages) = pages {
        router = router.layer(middleware::from_fn_with_state(pages, page::present));
    }
    if let Some(languages) = languages {
        router = router.layer(middleware::from_fn_with_state(languages, language::choose));
    }
    // Autour de tous les refus : un site autorisé doit pouvoir les lire.
    if let Some(cors) = cors {
        router = router.layer(cors);
    }
    router
        .layer(middleware::from_fn(log))
        .layer(middleware::from_fn_with_state(origins, client::identify))
        .layer(middleware::from_fn_with_state(
            is_development(),
            headers::add,
        ))
}

/// Protège les routes appelées par les autres services, déjà authentifiés.
pub(crate) fn internal(router: Router, limits: &Limits) -> Router {
    bounded(router, limits).layer(middleware::from_fn(log))
}

/// Borne la taille et la durée, et masque les pannes.
fn bounded(router: Router, limits: &Limits) -> Router {
    router
        .layer(DefaultBodyLimit::disable())
        .layer(middleware::from_fn_with_state(*limits, limits::check_size))
        .layer(CatchPanicLayer::custom(|_| {
            // Le message de la panne est déjà dans le journal du processus.
            Error::new(ErrorKind::Internal, "erreur interne").into_response()
        }))
        .layer(middleware::from_fn_with_state(
            limits.duration,
            stop_when_late,
        ))
}

async fn stop_when_late(State(limit): State<Duration>, request: Request, next: Next) -> Response {
    match tokio::time::timeout(limit, next.run(request)).await {
        Ok(response) => response,
        Err(_) => Error::new(ErrorKind::Unavailable, "traitement trop long").into_response(),
    }
}

/// Journalise sans les paramètres de l'URL ni les en-têtes, qui peuvent contenir un secret.
async fn log(request: Request, next: Next) -> Response {
    let method = request.method().clone();
    let path = request.uri().path().to_owned();
    let start = Instant::now();
    let response = next.run(request).await;
    let status = response.status();
    let milliseconds = start.elapsed().as_millis();
    if status >= StatusCode::INTERNAL_SERVER_ERROR {
        tracing::error!(%method, path, status = status.as_u16(), milliseconds, "requête");
    } else {
        tracing::info!(%method, path, status = status.as_u16(), milliseconds, "requête");
    }
    response
}

#[cfg(test)]
mod tests;
