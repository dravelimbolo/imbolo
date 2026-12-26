//! Vue d'ensemble des ressources, où qu'elles s'exécutent.

use std::convert::Infallible;
use std::sync::Arc;

use axum::Router;
use axum::extract::FromRequestParts;
use axum::http::request::Parts;

use super::visit::{Answer, Visit};
use crate::ErrorKind;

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
    pub(super) router: Router,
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

    /// Compte les éléments de chaque adresse, sans attendre l'une pour lire l'autre.
    ///
    /// Rend `None` pour une ressource que la personne ne peut pas lire.
    pub async fn counts(&self, visit: &Visit, paths: &[&'static str]) -> Vec<Option<Count>> {
        let tasks: Vec<_> = paths
            .iter()
            .map(|path| {
                let (site, visit, path) = (self.clone(), visit.clone(), *path);
                tokio::spawn(async move { site.count(&visit, path).await })
            })
            .collect();
        let mut counts = Vec::new();
        for task in tasks {
            counts.push(task.await.unwrap_or(Some(Count::Unavailable)));
        }
        counts
    }

    async fn count(&self, visit: &Visit, path: &str) -> Option<Count> {
        match self.read(visit, &format!("{path}?size=1")).await {
            Ok(Answer { total, .. }) => Some(total.map_or(Count::Unknown, Count::Known)),
            Err(error) => match error.kind {
                ErrorKind::Unauthenticated | ErrorKind::Forbidden => None,
                _ => Some(Count::Unavailable),
            },
        }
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
        let paths: Vec<_> = site.entries.iter().map(|entry| entry.api).collect();
        let counts = site.counts(&Visit::of(parts), &paths).await;
        let known = site.entries.iter().zip(counts);
        let known = known.filter_map(|(entry, count)| Some((*entry, count?)));
        Ok(Self(known.collect()))
    }
}
