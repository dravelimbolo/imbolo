//! Suppression d'un élément, après confirmation.

use askama::Template;
use axum::extract::State;
use axum::http::Method;
use axum::response::{IntoResponse, Response};
use imbolo_runtime::access::Routes;
use imbolo_runtime::input::Path;
use imbolo_runtime::page::{Page, Sent, Visit, done};
use imbolo_runtime::{ErrorKind, Result};
use serde_json::Value;

use crate::journal::Action;
use crate::resource::{Field, Resource};
use crate::shell::Shell;
use crate::value::{self, Cell};
use crate::{Here, OPEN, accounts};

#[derive(Template)]
#[template(path = "suppression.html")]
pub(crate) struct DeletePage {
    shell: Shell,
    title: String,
    item: String,
    lines: Vec<(&'static Field, Cell)>,
    /// Ce que la suppression entraîne.
    warning: &'static str,
    /// Raison du refus, vide avant la première demande.
    problem: String,
}

impl DeletePage {
    pub(crate) fn new(here: &Here, shell: Shell, item: &Value, problem: String) -> Self {
        let resource = here.resource;
        let columns = here.admin.0.settings.columns(resource);
        let reader = here.admin.0.settings.reader(resource, &shell.frame);
        let lines = columns
            .into_iter()
            .map(|field| (field, reader.cell(field, item)));
        Self {
            title: value::title(resource, item),
            item: format!("{}/{}", resource.page, value::key(item)),
            lines: lines.collect(),
            warning: warning(resource),
            shell,
            problem,
        }
    }

    pub(crate) fn warning(self, warning: &'static str) -> Self {
        Self { warning, ..self }
    }
}

/// Ce que la suppression entraîne pour cette ressource.
pub(crate) fn warning(resource: &Resource) -> &'static str {
    if resource.name == accounts::ACCOUNTS.name {
        return "Ses sessions se ferment aussitôt. Les éléments créés avec ce compte restent.";
    }
    "Cette action est définitive."
}

pub(crate) fn routes(page: &str) -> Routes<Here> {
    let path = format!("{page}/{{id}}/supprimer");
    Routes::new()
        .page(&path, OPEN, confirm)
        .action(&path, OPEN, delete)
}

async fn confirm(
    State(here): State<Here>,
    Path(id): Path<i64>,
    visit: Visit,
    shell: Shell,
) -> Result<Page<DeletePage>> {
    if !shell.frame.allows(here.resource.access.delete) {
        return Err(imbolo_runtime::Error::new(
            ErrorKind::Forbidden,
            "droit insuffisant",
        ));
    }
    let item = here.item(&visit, id).await?;
    Ok(Page(DeletePage::new(&here, shell, &item, String::new())))
}

async fn delete(
    State(here): State<Here>,
    Path(id): Path<i64>,
    visit: Visit,
    shell: Shell,
) -> Result<Response> {
    let path = format!("{}/{id}", here.resource.api);
    // Son nom ne sera plus lisible après.
    let item = here.item(&visit, id).await?;
    let site = &here.admin.0.site;
    match site
        .send(&visit, Method::DELETE, &path, Sent::Nothing)
        .await
    {
        Ok(_) => {
            let title = value::title(here.resource, &item);
            here.note(&visit, Action::Removal, id, &title, &[]).await;
            Ok(done(here.resource.page, "supprime")?.into_response())
        }
        // Un autre élément en dépend : la personne doit savoir pourquoi rien n'a changé.
        Err(error) if matches!(error.kind, ErrorKind::Conflict | ErrorKind::Invalid) => {
            let status = error.kind.status();
            let page = DeletePage::new(&here, shell, &item, error.message);
            Ok((status, Page(page)).into_response())
        }
        Err(error) => Err(error),
    }
}
