//! Fichiers joints à un élément.

use axum::extract::State;
use axum::http::Method;
use axum::response::IntoResponse;
use axum::response::Response;
use imbolo_runtime::access::{API_PREFIX, Routes};
use imbolo_runtime::file::{File, FileInfo, Sent as Upload};
use imbolo_runtime::input::Path;
use imbolo_runtime::page::{Sent, Visit, done};
use imbolo_runtime::{Error, ErrorKind, Result};
use serde_json::Value;

use crate::journal::Action;
use crate::resource::{Field, Resource};
use crate::shell::Shell;
use crate::{Here, OPEN, value};

/// Fichier d'un élément, présent ou non.
pub(crate) struct Attached {
    pub(crate) field: &'static Field,
    pub(crate) info: Option<FileInfo>,
    /// Adresse du contenu.
    pub(crate) content: String,
    /// Adresse qui le remplace.
    pub(crate) action: String,
}

impl Attached {
    pub(crate) fn all(resource: &Resource, id: i64, item: &Value) -> Vec<Self> {
        let files = resource.files().map(|field| {
            let place = format!("{id}/fichiers/{}", field.name);
            Self {
                field,
                info: value::file(field, item),
                content: format!("{API_PREFIX}{}/{place}", resource.api),
                action: format!("{}/{place}", resource.page),
            }
        });
        files.collect()
    }
}

pub(crate) fn routes(page: &str) -> Routes<Here> {
    let path = format!("{page}/{{id}}/fichiers/{{name}}");
    Routes::new()
        .action(&path, OPEN, replace)
        .action(&format!("{path}/retirer"), OPEN, remove)
}

impl Here {
    /// Adresse de l'API. Seul un nom connu de la ressource est accepté.
    fn file(&self, id: i64, name: &str) -> Result<String> {
        let field = self.resource.files().find(|field| field.name == name);
        let field = field.ok_or_else(|| Error::new(ErrorKind::NotFound, "aucun fichier"))?;
        Ok(format!(
            "{}/{id}/fichiers/{}",
            self.resource.api, field.name
        ))
    }

    async fn send(&self, visit: &Visit, path: &str, file: File) -> Result<()> {
        let query = serde_urlencoded::to_string([("name", &file.info.name)]).unwrap_or_default();
        let path = format!("{path}?{query}");
        let body = Sent::File(file.content);
        let sent = self.admin.0.site.send(visit, Method::PUT, &path, body);
        sent.await.map(drop)
    }

    /// Note le changement, puis rouvre l'élément.
    async fn back(&self, visit: &Visit, id: i64, name: &str) -> Result<Response> {
        let item = self.item(visit, id).await?;
        let title = value::title(self.resource, &item);
        self.note(visit, Action::Change, id, &title, &[name]).await;
        let page = format!("{}/{id}", self.resource.page);
        Ok(done(&page, "modifie")?.into_response())
    }
}

async fn replace(
    State(here): State<Here>,
    Path((id, name)): Path<(i64, String)>,
    visit: Visit,
    shell: Shell,
    upload: Result<Upload>,
) -> Result<Response> {
    let sent = match upload {
        Ok(Upload(file)) => here.send(&visit, &here.file(id, &name)?, file).await,
        Err(error) => Err(error),
    };
    match sent {
        Ok(()) => here.back(&visit, id, &name).await,
        Err(error) => here.refuse_file(&visit, shell, id, error).await,
    }
}

async fn remove(
    State(here): State<Here>,
    Path((id, name)): Path<(i64, String)>,
    visit: Visit,
) -> Result<Response> {
    let path = here.file(id, &name)?;
    let site = &here.admin.0.site;
    site.send(&visit, Method::DELETE, &path, Sent::Nothing)
        .await?;
    here.back(&visit, id, &name).await
}
