//! Vue d'ensemble des ressources, où qu'elles s'exécutent.

use std::convert::Infallible;
use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use axum::body::Body;
use axum::extract::{FromRequestParts, Request};
use axum::http::request::Parts;
use axum::http::{StatusCode, header};
use tower::ServiceExt;

use super::Total;
use crate::access::API_PREFIX;
use crate::protection::Client;

/// Temps laissé à une ressource avant de la dire indisponible.
const PATIENCE: Duration = Duration::from_secs(2);

/// Ressource qui a des pages.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Entry {
    /// Titre de la liste.
    pub title: &'static str,
    /// Adresse de la liste.
    pub page: &'static str,
    /// Adresse de l'API, sans sa version.
    pub api: &'static str,
}

/// Résultat d'une ressource.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Count {
    /// Nombre d'éléments.
    Known(u64),
    /// Réponse sans nombre total, par exemple d'une liste écrite à la main.
    Unknown,
    /// Service arrêté, en panne ou trop lent.
    Unavailable,
}

/// Ressources du projet, interrogées par leur API.
///
/// La requête passe par les mêmes routes qu'un navigateur, sans quitter le processus
/// pour un module local. Les droits restent donc vérifiés à un seul endroit.
#[derive(Clone)]
pub struct Site {
    router: Router,
    entries: Arc<[Entry]>,
}

impl Site {
    /// Réunit les ressources servies par `router`.
    #[must_use]
    pub fn new(router: Router, entries: &[Entry]) -> Self {
        Self {
            router,
            entries: entries.into(),
        }
    }

    async fn counts(&self, parts: &Parts) -> Vec<(Entry, Count)> {
        let tasks: Vec<_> = self
            .entries
            .iter()
            .map(|entry| {
                let request = request(entry, parts);
                tokio::spawn(count(self.router.clone(), *entry, request))
            })
            .collect();
        let mut counts = Vec::new();
        for (entry, task) in self.entries.iter().zip(tasks) {
            let found = task.await.unwrap_or(Some(Count::Unavailable));
            counts.extend(found.map(|count| (*entry, count)));
        }
        counts
    }
}

/// Ressources que la personne peut lire, dans l'ordre de `fw.toml`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Overview(pub Vec<(Entry, Count)>);

impl FromRequestParts<Site> for Overview {
    type Rejection = Infallible;

    async fn from_request_parts(
        parts: &mut Parts,
        site: &Site,
    ) -> std::result::Result<Self, Self::Rejection> {
        Ok(Self(site.counts(parts).await))
    }
}

/// Seule la session est transmise.
fn request(entry: &Entry, visit: &Parts) -> Request {
    let mut request = Request::new(Body::empty());
    if let Ok(uri) = format!("{API_PREFIX}{}?size=1", entry.api).parse() {
        *request.uri_mut() = uri;
    }
    for cookie in visit.headers.get_all(header::COOKIE) {
        request.headers_mut().append(header::COOKIE, cookie.clone());
    }
    if let Some(client) = visit.extensions.get::<Client>() {
        request.extensions_mut().insert(*client);
    }
    request
}

/// Rend `None` si la personne ne peut pas lire cette ressource.
async fn count(router: Router, entry: Entry, request: Request) -> Option<Count> {
    let answer = tokio::time::timeout(PATIENCE, router.oneshot(request)).await;
    let Ok(Ok(response)) = answer else {
        tracing::warn!(api = entry.api, "ressource trop lente");
        return Some(Count::Unavailable);
    };
    let status = response.status();
    if matches!(status, StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN) {
        return None;
    }
    if !status.is_success() {
        return Some(Count::Unavailable);
    }
    let total = response.headers().get(Total::HEADER);
    let total = total.and_then(|total| total.to_str().ok()?.parse().ok());
    Some(total.map_or(Count::Unknown, Count::Known))
}
