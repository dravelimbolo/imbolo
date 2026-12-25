//! Protection CSRF : un autre site ne peut pas agir au nom de l'utilisateur.
//!
//! Les navigateurs indiquent l'origine de chaque requête et une page ne peut pas
//! falsifier ces en-têtes. Aucun jeton n'est donc nécessaire dans les formulaires.

use std::sync::Arc;
use std::time::Duration;
use std::{env, io};

use axum::extract::{Request, State};
use axum::http::{HeaderMap, HeaderName, HeaderValue, Method, Uri, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use tower_http::cors::CorsLayer;

use super::client::Relayed;
use super::sockets::is_socket;
use crate::{Error, ErrorKind};

/// Autres sites autorisés à lire et modifier des données, séparés par des virgules.
const ORIGINS_VARIABLE: &str = "FW_TRUSTED_ORIGINS";

/// Sites de confiance, par exemple `https://admin.exemple.fr`.
#[derive(Clone)]
pub(super) struct TrustedOrigins(Arc<[String]>);

impl TrustedOrigins {
    pub(super) fn from_env() -> io::Result<Self> {
        Self::new(&env::var(ORIGINS_VARIABLE).unwrap_or_default())
    }

    pub(super) fn new(list: &str) -> io::Result<Self> {
        let origins = list
            .split(',')
            .map(str::trim)
            .filter(|text| !text.is_empty());
        let origins: Vec<_> = origins
            .map(|text| text.trim_end_matches('/').to_owned())
            .collect();
        let is_origin = |text: &String| {
            text.parse::<Uri>().is_ok_and(|uri| {
                uri.scheme().is_some() && uri.path() == "/" && uri.query().is_none()
            })
        };
        if !origins.iter().all(is_origin) {
            return Err(io::Error::other(format!(
                "{ORIGINS_VARIABLE} : adresses comme https://exemple.fr attendues"
            )));
        }
        Ok(Self(origins.into()))
    }

    /// Laisse ces sites lire les réponses, avec la session de la personne.
    ///
    /// La liste est exacte : `*` est refusé au démarrage, et aucune origine reçue n'est recopiée.
    pub(super) fn cors(&self) -> Option<CorsLayer> {
        let origins = self.0.iter().filter_map(|text| text.parse().ok());
        let origins: Vec<HeaderValue> = origins.collect();
        if origins.is_empty() {
            return None;
        }
        Some(
            CorsLayer::new()
                .allow_origin(origins)
                .allow_credentials(true)
                .allow_methods([
                    Method::GET,
                    Method::POST,
                    Method::PUT,
                    Method::PATCH,
                    Method::DELETE,
                ])
                .allow_headers([header::ACCEPT_LANGUAGE, header::CONTENT_TYPE])
                .expose_headers([
                    header::CONTENT_LANGUAGE,
                    header::RETRY_AFTER,
                    HeaderName::from_static("x-total-count"),
                ])
                .max_age(Duration::from_mins(10)),
        )
    }

    fn accept(&self, headers: &HeaderMap) -> bool {
        let text = |name| {
            headers
                .get(name)
                .map(|value| value.to_str().unwrap_or_default())
        };
        let origin = text("origin");
        if origin.is_some_and(|origin| self.0.iter().any(|trusted| trusted == origin)) {
            return true;
        }
        if let Some(site) = text("sec-fetch-site") {
            return matches!(site, "same-origin" | "none");
        }
        let Some(origin) = origin else {
            // Un navigateur envoie toujours l'un des deux : ce client n'en est pas un.
            return true;
        };
        let host = origin.split_once("://").map(|(_, host)| host);
        host.is_some() && host == text(header::HOST.as_str())
    }
}

pub(super) async fn check(
    State(origins): State<TrustedOrigins>,
    request: Request,
    next: Next,
) -> Response {
    // Ouvrir une connexion WebSocket donne un accès durable : ce n'est pas une simple lecture.
    let is_reading = !is_socket(request.headers())
        && matches!(
            *request.method(),
            Method::GET | Method::HEAD | Method::OPTIONS
        );
    // L'application principale a déjà contrôlé ce qu'elle relaie.
    let is_relayed = request.extensions().get::<Relayed>().is_some();
    if is_reading || is_relayed || origins.accept(request.headers()) {
        return next.run(request).await;
    }
    Error::new(ErrorKind::Forbidden, "requête envoyée par un autre site").into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn accepts(headers: &[(&'static str, &str)]) -> bool {
        let headers = headers
            .iter()
            .map(|(name, value)| (HeaderName::from_static(name), value.parse().unwrap()))
            .collect();
        let origins = TrustedOrigins::new("https://admin.exemple.fr/");
        origins.unwrap().accept(&headers)
    }

    #[test]
    fn distingue_les_origines() {
        let host = ("host", "exemple.fr");
        assert!(accepts(&[host]));
        assert!(accepts(&[host, ("sec-fetch-site", "same-origin")]));
        assert!(accepts(&[host, ("sec-fetch-site", "none")]));
        assert!(accepts(&[host, ("origin", "https://exemple.fr")]));
        assert!(accepts(&[
            host,
            ("sec-fetch-site", "cross-site"),
            ("origin", "https://admin.exemple.fr")
        ]));
        assert!(!accepts(&[host, ("sec-fetch-site", "cross-site")]));
        assert!(!accepts(&[host, ("sec-fetch-site", "same-site")]));
        assert!(!accepts(&[
            host,
            ("sec-fetch-site", "cross-site"),
            ("origin", "https://exemple.fr")
        ]));
        assert!(!accepts(&[
            host,
            ("origin", "https://exemple.fr.mechant.fr")
        ]));
        assert!(!accepts(&[host, ("origin", "https://mechant.fr")]));
        assert!(!accepts(&[host, ("origin", "null")]));
        assert!(!accepts(&[("origin", "null")]));
    }

    #[test]
    fn refuse_un_reglage_ambigu() {
        for list in ["exemple.fr", "https://exemple.fr/chemin", "*"] {
            assert!(TrustedOrigins::new(list).is_err(), "{list}");
        }
    }
}
