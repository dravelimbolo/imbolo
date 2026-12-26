//! Adresse du journal, en lecture seule.

use std::sync::Arc;

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use imbolo_runtime::access::{Access, Identity, Routes};
use imbolo_runtime::input::Query;
use imbolo_runtime::page::Total;
use imbolo_runtime::time::Instant;
use imbolo_runtime::utoipa::{self, IntoParams, ToSchema};
use imbolo_runtime::{Error, Result};
use serde::{Deserialize, Serialize};

use super::Service;
use crate::journal::{Action, Entry, Filter};
use crate::{Accounts, MAXIMUM_PAGE};

/// Droit d'ouvrir l'espace, le même que celui de ses écrans.
const OPEN: Access = Access::Permission("administration.ouvrir");

#[derive(Serialize, ToSchema)]
struct EntryResponse {
    id: i64,
    at: Instant,
    /// Adresse de la personne à ce moment.
    email: String,
    action: Action,
    resource: String,
    element: String,
    title: String,
    fields: Vec<String>,
}

impl TryFrom<Entry> for EntryResponse {
    type Error = Error;

    fn try_from(entry: Entry) -> Result<Self> {
        Ok(Self {
            id: entry.id,
            at: Instant::from_seconds(entry.at)?,
            email: entry.email,
            action: entry.action,
            resource: entry.resource,
            element: entry.element,
            title: entry.title,
            fields: entry.fields,
        })
    }
}

#[derive(Deserialize, IntoParams)]
struct Asked {
    /// Numéro de la page. La première porte le numéro 0.
    #[serde(default)]
    page: u64,
    /// Nombre d'actions par page, 100 au plus.
    #[serde(default = "maximum_page")]
    size: u64,
    /// Texte du nom de l'élément ou de l'adresse de la personne.
    #[serde(default)]
    search: String,
    /// Ressource exacte, comme `catalogue.produits`.
    resource: Option<String>,
    /// Identifiant exact de l'élément.
    element: Option<String>,
    /// `ajout`, `modification` ou `suppression`.
    #[param(inline)]
    action: Option<Action>,
    /// Vrai pour lire seulement ses propres actions.
    #[serde(default)]
    mine: bool,
}

const fn maximum_page() -> u64 {
    MAXIMUM_PAGE
}

pub(super) fn routes() -> Routes<Arc<Accounts>> {
    Routes::new()
        .get("/journal", OPEN, list)
        .summary("Journal : lire")
        .description(
            "Un administrateur lit tout. Une autre personne lit ses propres actions, ou celles \
             d'une ressource qu'elle a le droit de voir.",
        )
        .parameters::<Asked>()
        .returns_list::<EntryResponse>(StatusCode::OK)
}

async fn list(
    State(accounts): Service,
    reader: Identity,
    Query(asked): Query<Asked>,
) -> Result<(Total, Json<Vec<EntryResponse>>)> {
    let filter = Filter {
        search: asked.search,
        resource: asked.resource,
        element: asked.element,
        action: asked.action,
        author: asked.mine.then_some(reader.id),
    };
    let found = accounts.journal(&reader, &filter, asked.page, asked.size);
    let (total, entries) = found.await?;
    let entries = entries.into_iter().map(TryInto::try_into);
    Ok((Total(total), Json(entries.collect::<Result<_>>()?)))
}
