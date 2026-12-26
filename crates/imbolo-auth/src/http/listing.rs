//! Page demandée d'une liste.

use imbolo_runtime::utoipa::{self, IntoParams};
use serde::Deserialize;

use crate::MAXIMUM_PAGE;

#[derive(Deserialize, IntoParams)]
pub(super) struct Listing {
    /// Numéro de la page. La première porte le numéro 0.
    #[serde(default)]
    pub(super) page: u64,
    /// Nombre d'éléments par page, 100 au plus.
    #[serde(default = "maximum_page")]
    pub(super) size: u64,
    /// Garde les éléments dont le nom ou l'adresse contient ce texte.
    #[serde(default)]
    pub(super) search: String,
}

const fn maximum_page() -> u64 {
    MAXIMUM_PAGE
}
