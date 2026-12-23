//! Erreur commune aux contrats, transportable entre deux services.

use axum::Json;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde::{Deserialize, Serialize};

/// Résultat d'un contrat ou d'un cas d'usage.
pub type Result<T> = std::result::Result<T, Error>;

/// Famille d'erreur, indépendante du protocole.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorKind {
    /// Donnée absente.
    NotFound,
    /// État incompatible avec la demande.
    Conflict,
    /// Demande incorrecte.
    Invalid,
    /// Identité absente ou invalide.
    Unauthenticated,
    /// Droit insuffisant.
    Forbidden,
    /// Limite de débit atteinte.
    TooManyRequests,
    /// Panne imprévue, détaillée seulement dans le journal.
    Internal,
    /// Dépendance injoignable ou réponse inexploitable.
    Unavailable,
}

/// Erreur présentée à l'appelant.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[error("{message}")]
pub struct Error {
    /// Famille de l'erreur.
    pub kind: ErrorKind,
    /// Explication lisible, sans détail interne.
    pub message: String,
}

impl Error {
    /// Construit une erreur.
    pub fn new(kind: ErrorKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
        }
    }
}

impl IntoResponse for Error {
    fn into_response(self) -> Response {
        let status = match self.kind {
            ErrorKind::NotFound => StatusCode::NOT_FOUND,
            ErrorKind::Conflict => StatusCode::CONFLICT,
            ErrorKind::Invalid => StatusCode::UNPROCESSABLE_ENTITY,
            ErrorKind::Unauthenticated => StatusCode::UNAUTHORIZED,
            ErrorKind::Forbidden => StatusCode::FORBIDDEN,
            ErrorKind::TooManyRequests => StatusCode::TOO_MANY_REQUESTS,
            ErrorKind::Internal => StatusCode::INTERNAL_SERVER_ERROR,
            ErrorKind::Unavailable => StatusCode::SERVICE_UNAVAILABLE,
        };
        (status, Json(self)).into_response()
    }
}
