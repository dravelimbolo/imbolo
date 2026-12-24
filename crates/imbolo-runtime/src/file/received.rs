//! Lecture d'un fichier envoyé par l'API ou par une page.

use axum::body::Bytes;
use axum::extract::{FromRequest, Multipart, Request};
use axum::http::{StatusCode, header};
use serde::Deserialize;
use utoipa::IntoParams;

use super::File;
use crate::{Error, ErrorKind, Result};

/// Nom du fichier envoyé par l'API.
#[derive(Deserialize, IntoParams)]
pub(super) struct FileName {
    /// Nom affiché, par exemple `photo.png`.
    #[serde(default)]
    pub(super) name: String,
}

/// Contenu envoyé seul, sous le type `application/octet-stream`.
pub(super) struct Content(pub(super) Vec<u8>);

impl<S: Send + Sync> FromRequest<S> for Content {
    type Rejection = Error;

    async fn from_request(request: Request, state: &S) -> Result<Self> {
        let content_type = request.headers().get(header::CONTENT_TYPE);
        if content_type.is_none_or(|value| value != super::UNKNOWN) {
            return Err(Error::new(
                ErrorKind::Invalid,
                "envoyer le fichier avec le type application/octet-stream",
            ));
        }
        let content = Bytes::from_request(request, state).await;
        let content = content.map_err(|error| refused(error.status()))?;
        Ok(Self(content.into()))
    }
}

/// Premier fichier d'un formulaire HTML.
pub(super) struct Sent(pub(super) File);

impl<S: Send + Sync> FromRequest<S> for Sent {
    type Rejection = Error;

    async fn from_request(request: Request, state: &S) -> Result<Self> {
        let form = Multipart::from_request(request, state).await;
        let mut form = form.map_err(|error| refused(error.status()))?;
        while let Some(field) = form
            .next_field()
            .await
            .map_err(|error| refused(error.status()))?
        {
            let Some(name) = field.file_name().map(str::to_owned) else {
                continue;
            };
            let content = field.bytes().await;
            let content = content.map_err(|error| refused(error.status()))?;
            return File::new(&name, content.into()).map(Self);
        }
        File::new("", Vec::new()).map(Self)
    }
}

fn refused(status: StatusCode) -> Error {
    if status == StatusCode::PAYLOAD_TOO_LARGE {
        Error::too_large()
    } else {
        Error::new(ErrorKind::Invalid, "envoi de fichier incorrect")
    }
}
