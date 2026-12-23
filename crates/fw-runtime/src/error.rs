//! Erreur commune aux contrats, transportable entre deux services.

use std::collections::BTreeMap;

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
    /// Contenu plus grand que la limite.
    TooLarge,
    /// Limite de débit atteinte.
    TooManyRequests,
    /// Panne imprévue, détaillée seulement dans le journal.
    Internal,
    /// Dépendance injoignable ou réponse inexploitable.
    Unavailable,
}

impl ErrorKind {
    /// Code HTTP correspondant.
    #[must_use]
    pub const fn status(self) -> StatusCode {
        match self {
            Self::NotFound => StatusCode::NOT_FOUND,
            Self::Conflict => StatusCode::CONFLICT,
            Self::Invalid => StatusCode::UNPROCESSABLE_ENTITY,
            Self::Unauthenticated => StatusCode::UNAUTHORIZED,
            Self::Forbidden => StatusCode::FORBIDDEN,
            Self::TooLarge => StatusCode::PAYLOAD_TOO_LARGE,
            Self::TooManyRequests => StatusCode::TOO_MANY_REQUESTS,
            Self::Internal => StatusCode::INTERNAL_SERVER_ERROR,
            Self::Unavailable => StatusCode::SERVICE_UNAVAILABLE,
        }
    }
}

/// Erreur présentée à l'appelant.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[error("{message}")]
pub struct Error {
    /// Famille de l'erreur.
    pub kind: ErrorKind,
    /// Explication lisible, sans détail interne.
    pub message: String,
    /// Explication par champ, si la demande est incorrecte.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub fields: BTreeMap<String, String>,
}

impl Error {
    /// Construit une erreur.
    pub fn new(kind: ErrorKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
            fields: BTreeMap::new(),
        }
    }

    pub(crate) fn too_large() -> Self {
        Self::new(ErrorKind::TooLarge, "le contenu envoyé est trop volumineux")
    }

    /// Réunit les erreurs de plusieurs champs.
    pub fn invalid_fields<N: Into<String>, M: Into<String>>(
        errors: impl IntoIterator<Item = (N, M)>,
    ) -> Self {
        let errors = errors.into_iter();
        Self {
            fields: errors
                .map(|(name, message)| (name.into(), message.into()))
                .collect(),
            ..Self::new(ErrorKind::Invalid, "certains champs sont incorrects")
        }
    }
}

impl IntoResponse for Error {
    fn into_response(self) -> Response {
        let status = self.kind.status();
        let mut response = (status, Json(&self)).into_response();
        // Permet de présenter la même erreur dans une page.
        response.extensions_mut().insert(self);
        response
    }
}
