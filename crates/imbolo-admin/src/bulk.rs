//! Suppression de plusieurs éléments, après confirmation.
//!
//! Chaque élément passe par l'API, l'un après l'autre : un refus n'arrête pas les suivants.

use askama::Template;
use axum::extract::{RawForm, RawQuery, State};
use axum::http::Method;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use imbolo_runtime::access::Routes;
use imbolo_runtime::page::{Page, Sent, Visit, done, go_to};
use imbolo_runtime::{Error, ErrorKind, Result};

use crate::shell::Shell;
use crate::{Here, OPEN, delete, value};

/// Éléments traités en une fois. Une page de liste en montre moins.
const MAXIMUM: usize = 100;

#[derive(Template)]
#[template(path = "suppression_groupee.html")]
struct BulkPage {
    shell: Shell,
    /// Adresse de la liste.
    list: &'static str,
    items: Vec<Chosen>,
    warning: &'static str,
    /// Nombre d'éléments déjà supprimés, après un refus partiel.
    done: usize,
}

pub(crate) struct Chosen {
    pub(crate) id: i64,
    pub(crate) title: String,
    /// Raison du refus, vide avant la demande.
    pub(crate) problem: String,
}

pub(crate) fn routes(page: &str) -> Routes<Here> {
    // Le tiret distingue cette adresse du nom d'un groupe.
    let path = format!("{page}/suppression-groupee");
    Routes::new()
        .page(&path, OPEN, confirm)
        .action(&path, OPEN, remove)
}

/// Champs d'un formulaire, dans leur ordre.
pub(crate) fn pairs(text: &[u8]) -> Result<Vec<(String, String)>> {
    serde_urlencoded::from_bytes(text)
        .map_err(|_| Error::new(ErrorKind::Invalid, "formulaire incorrect"))
}

/// Numéros choisis, chacun une seule fois. Une autre valeur est ignorée.
pub(crate) fn ids(text: &[u8]) -> Result<Vec<i64>> {
    let pairs = pairs(text)?;
    let chosen = pairs.iter().filter(|(name, _)| name == "id");
    let mut ids: Vec<i64> = chosen.filter_map(|(_, id)| id.parse().ok()).collect();
    ids.sort_unstable();
    ids.dedup();
    if ids.len() > MAXIMUM {
        return Err(Error::new(
            ErrorKind::Invalid,
            "choisissez 100 éléments au plus",
        ));
    }
    Ok(ids)
}

impl Here {
    fn removable(&self, shell: &Shell) -> Result<()> {
        if shell.frame.allows(self.resource.access.delete) {
            return Ok(());
        }
        Err(Error::new(ErrorKind::Forbidden, "droit insuffisant"))
    }

    /// Nom de l'élément, ou rien s'il a déjà disparu.
    pub(crate) async fn chosen(&self, visit: &Visit, id: i64) -> Result<Option<Chosen>> {
        match self.item(visit, id).await {
            Ok(item) => Ok(Some(Chosen {
                id,
                title: value::title(self.resource, &item),
                problem: String::new(),
            })),
            Err(error) if error.kind == ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error),
        }
    }
}

async fn confirm(
    State(here): State<Here>,
    RawQuery(query): RawQuery,
    visit: Visit,
    shell: Shell,
) -> Result<Response> {
    here.removable(&shell)?;
    let mut items = Vec::new();
    for id in ids(query.unwrap_or_default().as_bytes())? {
        items.extend(here.chosen(&visit, id).await?);
    }
    if items.is_empty() {
        return Ok(go_to(here.resource.page)?.into_response());
    }
    let page = BulkPage {
        shell,
        list: here.resource.page,
        items,
        warning: delete::warning(here.resource),
        done: 0,
    };
    Ok(Page(page).into_response())
}

async fn remove(
    State(here): State<Here>,
    visit: Visit,
    shell: Shell,
    RawForm(body): RawForm,
) -> Result<Response> {
    here.removable(&shell)?;
    let mut done_count = 0;
    let mut refused = Vec::new();
    for id in ids(&body)? {
        let Some(chosen) = here.chosen(&visit, id).await? else {
            continue;
        };
        let path = format!("{}/{id}", here.resource.api);
        let site = &here.admin.0.site;
        let sent = site.send(&visit, Method::DELETE, &path, Sent::Nothing);
        match sent.await {
            Ok(_) => done_count += 1,
            Err(error) => refused.push(Chosen {
                problem: error.message,
                ..chosen
            }),
        }
    }
    if refused.is_empty() {
        let notice = if done_count > 1 {
            "supprimes"
        } else {
            "supprime"
        };
        return Ok(done(here.resource.page, notice)?.into_response());
    }
    let page = BulkPage {
        shell,
        list: here.resource.page,
        items: refused,
        warning: delete::warning(here.resource),
        done: done_count,
    };
    Ok((StatusCode::CONFLICT, Page(page)).into_response())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lit_les_numeros_une_seule_fois() {
        let read = ids(b"id=3&id=1&id=3&autre=9&id=..%2Fcomptes");
        assert_eq!(read.ok(), Some(vec![1, 3]));
        let many: Vec<_> = (0..101).map(|id| format!("id={id}")).collect();
        assert!(ids(many.join("&").as_bytes()).is_err());
    }
}
