//! Adresses du journal de l'administration.

use std::sync::Arc;

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use imbolo_runtime::access::{Access, Identity, Routes};
use imbolo_runtime::input::{Input, Query};
use imbolo_runtime::page::Total;
use imbolo_runtime::time::Instant;
use imbolo_runtime::utoipa::{self, IntoParams, ToSchema};
use imbolo_runtime::{Error, Result};
use serde::{Deserialize, Serialize};

use super::Service;
use crate::journal::{Action, Deed, Entry, Filter};
use crate::{Accounts, MAXIMUM_PAGE};

/// Droit d'ouvrir l'espace, le même que celui de ses écrans.
const OPEN: Access = Access::Permission("administration.ouvrir");

/// Ce qui a été fait.
#[derive(Serialize, Deserialize, ToSchema, Clone, Copy)]
#[serde(rename_all = "lowercase")]
enum ActionName {
    Ajout,
    Modification,
    Suppression,
}

impl From<ActionName> for Action {
    fn from(name: ActionName) -> Self {
        match name {
            ActionName::Ajout => Self::Addition,
            ActionName::Modification => Self::Change,
            ActionName::Suppression => Self::Removal,
        }
    }
}

impl From<Action> for ActionName {
    fn from(action: Action) -> Self {
        match action {
            Action::Addition => Self::Ajout,
            Action::Change => Self::Modification,
            Action::Removal => Self::Suppression,
        }
    }
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
struct NewEntry {
    action: ActionName,
    /// Nom de la ressource, comme `catalogue.produits`.
    resource: String,
    /// Identifiant de l'élément.
    element: String,
    /// Nom de l'élément.
    title: String,
    /// Noms des champs changés, sans leurs valeurs.
    #[serde(default)]
    fields: Vec<String>,
}

#[derive(Serialize, ToSchema)]
struct EntryResponse {
    id: i64,
    at: Instant,
    /// Adresse de la personne à ce moment.
    email: String,
    action: ActionName,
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
            action: entry.action.into(),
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
    action: Option<ActionName>,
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
        .summary("Journal de l'administration : lire")
        .description(
            "Un administrateur lit tout. Une autre personne lit ses propres actions, ou celles \
             d'une ressource qu'elle a le droit de voir.",
        )
        .parameters::<Asked>()
        .returns_list::<EntryResponse>(StatusCode::OK)
        .post("/journal", OPEN, add)
        .summary("Journal de l'administration : noter une action")
        .description("L'auteur est toujours la personne connectée.")
        .accepts::<NewEntry>()
        .answers(StatusCode::NO_CONTENT)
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
        action: asked.action.map(Into::into),
        author: asked.mine.then_some(reader.id),
    };
    let found = accounts.journal(&reader, &filter, asked.page, asked.size);
    let (total, entries) = found.await?;
    let entries = entries.into_iter().map(TryInto::try_into);
    Ok((Total(total), Json(entries.collect::<Result<_>>()?)))
}

async fn add(
    State(accounts): Service,
    author: Identity,
    Input(entry): Input<NewEntry>,
) -> Result<StatusCode> {
    let deed = Deed {
        action: entry.action.into(),
        resource: entry.resource,
        element: entry.element,
        title: entry.title,
        fields: entry.fields,
    };
    accounts.note(author.id, deed).await?;
    Ok(StatusCode::NO_CONTENT)
}
