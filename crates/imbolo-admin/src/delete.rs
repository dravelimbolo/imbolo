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

use crate::resource::{Field, Resource};
use crate::shell::Shell;
use crate::value::{self, Cell};
use crate::{Here, OPEN};

#[derive(Template)]
#[template(path = "suppression.html")]
struct DeletePage {
    shell: Shell,
    resource: &'static Resource,
    title: String,
    item: String,
    lines: Vec<(&'static Field, Cell)>,
    /// Raison du refus, vide avant la première demande.
    problem: String,
}

impl DeletePage {
    fn new(here: &Here, shell: Shell, id: i64, item: &Value, problem: String) -> Self {
        let resource = here.resource;
        let columns = here.admin.0.settings.columns(resource);
        let reader = here.admin.0.settings.reader(resource, &shell.frame);
        let lines = columns
            .into_iter()
            .map(|field| (field, reader.cell(field, item)));
        Self {
            title: value::title(resource, item),
            item: format!("{}/{id}", resource.page),
            lines: lines.collect(),
            shell,
            resource,
            problem,
        }
    }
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
    Ok(Page(DeletePage::new(
        &here,
        shell,
        id,
        &item,
        String::new(),
    )))
}

async fn delete(
    State(here): State<Here>,
    Path(id): Path<i64>,
    visit: Visit,
    shell: Shell,
) -> Result<Response> {
    let path = format!("{}/{id}", here.resource.api);
    let site = &here.admin.0.site;
    match site
        .send(&visit, Method::DELETE, &path, Sent::Nothing)
        .await
    {
        Ok(_) => Ok(done(here.resource.page, "supprime")?.into_response()),
        // Un autre élément en dépend : la personne doit savoir pourquoi rien n'a changé.
        Err(error) if matches!(error.kind, ErrorKind::Conflict | ErrorKind::Invalid) => {
            let item = here.item(&visit, id).await?;
            let status = error.kind.status();
            let page = DeletePage::new(&here, shell, id, &item, error.message);
            Ok((status, Page(page)).into_response())
        }
        Err(error) => Err(error),
    }
}
