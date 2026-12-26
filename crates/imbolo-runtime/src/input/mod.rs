//! Lecture des requêtes, avec des erreurs rattachées à leur champ.

mod criteria;
mod fields;
mod form;

use axum::body::Bytes;
use axum::extract::rejection::{PathRejection, QueryRejection};
use axum::extract::{FromRequest, FromRequestParts, Request};
use axum::http::{Extensions, HeaderMap, header};
use axum::response::{IntoResponse, Response};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};
use utoipa::ToSchema;

use crate::time::Zone;
use crate::{Error, ErrorKind, Result};
pub use criteria::{Criteria, Order};
use fields::Source;
pub use form::{Form, FormState};

/// Champs et cases cochées d'un formulaire. Au-delà, le lire occuperait le serveur.
const MAXIMUM_PAIRS: usize = 2_000;

/// Corps d'une requête, en JSON ou envoyé par un formulaire HTML.
///
/// Toutes les erreurs de lecture sont rendues ensemble, une par champ.
#[derive(Debug, Clone, Copy)]
pub struct Input<T>(pub T);

impl<T: DeserializeOwned, S: Send + Sync> FromRequest<S> for Input<T> {
    type Rejection = Response;

    async fn from_request(request: Request, state: &S) -> std::result::Result<Self, Response> {
        let source = source(request.headers(), request.extensions());
        let bytes = Bytes::from_request(request, state).await;
        // Un corps trop grand garde sa réponse 413.
        let bytes = bytes.map_err(IntoResponse::into_response)?;
        let parsed = source.and_then(|source| parse(&source, &bytes));
        parsed.map(Self).map_err(IntoResponse::into_response)
    }
}

fn source(headers: &HeaderMap, extensions: &Extensions) -> Result<Source> {
    let content_type = headers.get(header::CONTENT_TYPE);
    let content_type = content_type.and_then(|value| value.to_str().ok());
    let essence = content_type.unwrap_or_default().split(';').next();
    match essence.unwrap_or_default().trim().to_lowercase().as_str() {
        "application/json" => Ok(Source::Json),
        "application/x-www-form-urlencoded" => Ok(Source::Form(Zone::of(headers, extensions))),
        _ => Err(invalid("envoyer du JSON ou un formulaire")),
    }
}

fn parse<T: DeserializeOwned>(source: &Source, bytes: &[u8]) -> Result<T> {
    let object = match source {
        Source::Json => match serde_json::from_slice(bytes) {
            Ok(Value::Object(object)) => object,
            Ok(_) => return Err(invalid("un objet JSON est attendu")),
            Err(_) => return Err(invalid("JSON incorrect")),
        },
        Source::Form(_) => {
            let values = form::joined(pairs(bytes)?).into_iter();
            values
                .map(|(name, text)| (name, Value::String(text)))
                .collect::<Map<_, _>>()
        }
    };
    fields::read(object, source)
}

fn pairs(bytes: &[u8]) -> Result<Vec<(String, String)>> {
    let separators = bytes.iter().filter(|byte| **byte == b'&');
    if separators.count() >= MAXIMUM_PAIRS {
        return Err(invalid("trop de champs"));
    }
    serde_urlencoded::from_bytes(bytes).map_err(|_| invalid("formulaire incorrect"))
}

fn invalid(message: &str) -> Error {
    Error::new(ErrorKind::Invalid, message)
}

/// Élément proposé dans une liste de choix.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct Choice {
    /// Identifiant à enregistrer.
    pub id: i64,
    /// Texte affiché.
    pub label: String,
}

/// Partie variable d'une adresse, comme `{id}`.
#[derive(Debug, Clone, Copy, FromRequestParts)]
#[from_request(via(axum::extract::Path), rejection(Error))]
pub struct Path<T>(pub T);

impl From<PathRejection> for Error {
    fn from(_: PathRejection) -> Self {
        invalid("adresse incorrecte")
    }
}

/// Paramètres placés après `?`.
#[derive(Debug, Clone, Copy, FromRequestParts)]
#[from_request(via(axum::extract::Query), rejection(Error))]
pub struct Query<T>(pub T);

impl From<QueryRejection> for Error {
    fn from(_: QueryRejection) -> Self {
        invalid("paramètres incorrects")
    }
}

#[cfg(test)]
mod tests;
