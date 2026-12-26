//! Demandes qu'une page adresse à l'API du projet, au nom de la personne qui l'a ouverte.

use std::convert::Infallible;
use std::time::Duration;

use axum::body::{Body, Bytes, to_bytes};
use axum::extract::{FromRequestParts, Request};
use axum::http::request::Parts;
use axum::http::{Extensions, HeaderMap, HeaderValue, Method, header};
use axum::response::Response;
use serde_json::Value;
use tower::ServiceExt;

use super::{Site, Total};
use crate::access::API_PREFIX;
use crate::language::Language;
use crate::protection::Client;
use crate::time::Zone;
use crate::{Error, ErrorKind, Result};

/// Temps laissé à une lecture avant de dire la ressource indisponible.
const PATIENCE: Duration = Duration::from_secs(2);
/// Une réponse plus longue ne vient pas d'une liste rendue par pages.
const MAXIMUM_ANSWER: usize = 16 * 1024 * 1024;

/// Personne qui ouvre une page : sa session, son adresse, sa langue et son fuseau.
#[derive(Clone)]
pub struct Visit {
    headers: HeaderMap,
    extensions: Extensions,
}

impl Visit {
    /// Seuls ces éléments passent d'une demande à l'autre.
    pub(super) fn of(parts: &Parts) -> Self {
        let mut headers = HeaderMap::new();
        for cookie in parts.headers.get_all(header::COOKIE) {
            headers.append(header::COOKIE, cookie.clone());
        }
        let mut extensions = Extensions::new();
        if let Some(client) = parts.extensions.get::<Client>() {
            extensions.insert(*client);
        }
        if let Some(language) = parts.extensions.get::<Language>() {
            extensions.insert(language.clone());
        }
        extensions.insert(Zone::of(&parts.headers, &parts.extensions));
        Self {
            headers,
            extensions,
        }
    }

    fn request(&self, method: Method, path: &str, body: Sent) -> Result<Request> {
        let uri = format!("{API_PREFIX}{path}").parse();
        let mut request = Request::new(Body::empty());
        *request.uri_mut() =
            uri.map_err(|_| Error::new(ErrorKind::Invalid, "adresse incorrecte"))?;
        *request.method_mut() = method;
        *request.headers_mut() = self.headers.clone();
        *request.extensions_mut() = self.extensions.clone();
        let (kind, content) = match body {
            Sent::Nothing => return Ok(request),
            Sent::Form(text) => ("application/x-www-form-urlencoded", Bytes::from(text)),
            Sent::Json(content) => ("application/json", Bytes::from(content.to_string())),
            Sent::File(content) => ("application/octet-stream", Bytes::from(content)),
        };
        let headers = request.headers_mut();
        headers.insert(header::CONTENT_TYPE, HeaderValue::from_static(kind));
        *request.body_mut() = Body::from(content);
        Ok(request)
    }
}

impl<S: Sync> FromRequestParts<S> for Visit {
    type Rejection = Infallible;

    async fn from_request_parts(
        parts: &mut Parts,
        _: &S,
    ) -> std::result::Result<Self, Self::Rejection> {
        Ok(Self::of(parts))
    }
}

/// Contenu envoyé à l'API.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Sent {
    /// Aucun contenu.
    Nothing,
    /// Champs d'un formulaire, tels que le navigateur les écrit.
    Form(String),
    /// Valeur, pour une demande qui contient une liste.
    Json(Value),
    /// Contenu d'un fichier.
    File(Vec<u8>),
}

/// Réponse de l'API.
#[derive(Debug, Clone, PartialEq)]
pub struct Answer {
    /// Nombre total d'éléments, si la réponse est une liste qui l'annonce.
    pub total: Option<u64>,
    /// Contenu, `null` si la réponse est vide.
    pub content: Value,
    /// Cookies posés par l'API, à rendre au navigateur après une connexion.
    pub cookies: Vec<HeaderValue>,
}

impl Site {
    /// Lit une adresse de l'API, écrite sans sa version.
    ///
    /// # Errors
    ///
    /// Rend l'erreur de l'API, ou une indisponibilité si elle tarde à répondre.
    pub async fn read(&self, visit: &Visit, path: &str) -> Result<Answer> {
        let answer = self.send(visit, Method::GET, path, Sent::Nothing);
        let answer = tokio::time::timeout(PATIENCE, answer).await;
        answer.unwrap_or_else(|_| {
            tracing::warn!(path, "ressource trop lente");
            Err(unavailable())
        })
    }

    /// Envoie une demande à l'API. Les règles de l'adresse s'appliquent comme à un navigateur.
    ///
    /// Une écriture n'est pas interrompue ici : son résultat serait inconnu.
    ///
    /// # Errors
    ///
    /// Rend l'erreur de l'API, avec le message de chaque champ refusé.
    pub async fn send(
        &self,
        visit: &Visit,
        method: Method,
        path: &str,
        body: Sent,
    ) -> Result<Answer> {
        let response = self.respond(visit.request(method, path, body)?).await;
        let status = response.status();
        let total = total(&response);
        let cookies = response.headers().get_all(header::SET_COOKIE);
        let cookies = cookies.iter().cloned().collect();
        let known = response.extensions().get::<Error>().cloned();
        let bytes = to_bytes(response.into_body(), MAXIMUM_ANSWER).await;
        let bytes = bytes.map_err(|_| unavailable())?;
        if !status.is_success() {
            // Un service relayé n'envoie que le texte de son erreur.
            let sent = || serde_json::from_slice(&bytes).ok();
            return Err(known.or_else(sent).unwrap_or_else(unavailable));
        }
        let content = if bytes.is_empty() {
            Value::Null
        } else {
            serde_json::from_slice(&bytes).map_err(|_| unavailable())?
        };
        Ok(Answer {
            total,
            content,
            cookies,
        })
    }

    async fn respond(&self, request: Request) -> Response {
        let answer = self.router.clone().oneshot(request).await;
        answer.unwrap_or_else(|never| match never {})
    }
}

fn total(response: &Response) -> Option<u64> {
    let total = response.headers().get(Total::HEADER)?;
    total.to_str().ok()?.parse().ok()
}

fn unavailable() -> Error {
    Error::new(
        ErrorKind::Unavailable,
        "cette ressource ne répond pas pour le moment",
    )
}
