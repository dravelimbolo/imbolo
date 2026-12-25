//! Fichiers joints à un élément : réception, réponse et stockage attendu.
//!
//! Le type annoncé par le navigateur n'est jamais cru. Seule une image reconnue
//! s'affiche, tout autre fichier se télécharge.

mod received;
mod routes;

use std::collections::HashMap;

use async_trait::async_trait;
use axum::http::{HeaderValue, header};
use axum::response::{IntoResponse, Response};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

pub use received::Sent;

use crate::{Error, ErrorKind, Result};

/// Type d'un fichier non reconnu.
const UNKNOWN: &str = "application/octet-stream";
/// Formats reconnus à leurs premiers octets.
const SIGNATURES: [(&[u8], &str); 5] = [
    (b"\x89PNG\r\n\x1a\n", "image/png"),
    (b"\xff\xd8\xff", "image/jpeg"),
    (b"GIF87a", "image/gif"),
    (b"GIF89a", "image/gif"),
    (b"%PDF-", "application/pdf"),
];
const MAXIMUM_NAME_LENGTH: usize = 255;
/// Un fichier ouvert seul ne peut rien charger ni exécuter.
const CONTENT_POLICY: &str = "default-src 'none'; sandbox";

/// Description d'un fichier, sans son contenu.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct FileInfo {
    /// Nom donné par la personne, à afficher seulement.
    pub name: String,
    /// Type reconnu dans le contenu, et non celui annoncé.
    pub media_type: String,
    /// Taille en octets.
    pub size: i64,
}

impl FileInfo {
    /// Indique si une page peut montrer ce fichier.
    #[must_use]
    pub fn is_image(&self) -> bool {
        self.media_type.starts_with("image/")
    }
}

/// Fichier et son contenu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct File {
    /// Description.
    pub info: FileInfo,
    /// Contenu, tel qu'il a été reçu.
    pub content: Vec<u8>,
}

impl File {
    /// Prépare un fichier reçu.
    ///
    /// # Errors
    ///
    /// Renvoie une erreur si le fichier est vide.
    pub fn new(name: &str, content: Vec<u8>) -> Result<Self> {
        if content.is_empty() {
            return Err(Error::new(ErrorKind::Invalid, "choisir un fichier"));
        }
        let info = FileInfo {
            name: plain_name(name),
            media_type: recognize(&content).to_owned(),
            size: i64::try_from(content.len()).unwrap_or(i64::MAX),
        };
        Ok(Self { info, content })
    }
}

/// Dernière partie d'un chemin, sans caractère invisible.
fn plain_name(name: &str) -> String {
    let name = name.rsplit(['/', '\\']).next().unwrap_or_default();
    let letters = name.chars().filter(|letter| !letter.is_control());
    let name: String = letters.take(MAXIMUM_NAME_LENGTH).collect();
    let name = name.trim();
    if name.is_empty() { "fichier" } else { name }.to_owned()
}

fn recognize(content: &[u8]) -> &'static str {
    if content.starts_with(b"RIFF") && content.get(8..12) == Some(b"WEBP") {
        return "image/webp";
    }
    let known = SIGNATURES
        .iter()
        .find(|(start, _)| content.starts_with(start));
    known.map_or(UNKNOWN, |(_, name)| name)
}

impl IntoResponse for File {
    fn into_response(self) -> Response {
        let place = if self.info.is_image() {
            "inline"
        } else {
            "attachment"
        };
        let name = encoded(&self.info.name);
        let disposition = format!("{place}; filename=\"fichier\"; filename*=UTF-8''{name}");
        let media_type = HeaderValue::from_str(&self.info.media_type);
        let headers = [
            (
                header::CONTENT_TYPE,
                media_type.unwrap_or(HeaderValue::from_static(UNKNOWN)),
            ),
            (
                header::CONTENT_DISPOSITION,
                HeaderValue::from_str(&disposition)
                    .unwrap_or(HeaderValue::from_static("attachment")),
            ),
            (
                header::CONTENT_SECURITY_POLICY,
                HeaderValue::from_static(CONTENT_POLICY),
            ),
            // Le fichier peut être réservé à certaines personnes, puis remplacé.
            (
                header::CACHE_CONTROL,
                HeaderValue::from_static("private, no-store"),
            ),
        ];
        (headers, self.content).into_response()
    }
}

/// Écriture d'un nom dans un en-tête, selon la RFC 8187.
fn encoded(name: &str) -> String {
    let mut text = String::new();
    for byte in name.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
            text.push(char::from(byte));
        } else {
            text.push_str(&format!("%{byte:02X}"));
        }
    }
    text
}

/// Fichiers joints aux éléments d'une ressource, un au plus par élément.
#[async_trait]
pub trait FileStore: Send + Sync {
    /// Descriptions des fichiers de ces éléments, sans lire leur contenu.
    async fn describe(&self, items: Vec<i64>) -> Result<HashMap<i64, FileInfo>>;
    /// Fichier d'un élément, ou `None` s'il n'en a pas.
    async fn read(&self, item: i64) -> Result<Option<File>>;
    /// Ajoute ou remplace le fichier. Rend `false` si l'élément n'existe pas.
    async fn write(&self, item: i64, file: File) -> Result<bool>;
    /// Retire le fichier. Rend `false` si l'élément n'en a pas.
    async fn remove(&self, item: i64) -> Result<bool>;
}

#[cfg(test)]
mod tests;
