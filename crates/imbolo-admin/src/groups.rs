//! Groupes et leurs droits, réservés à l'administrateur.

use askama::Template;
use axum::extract::State;
use axum::http::Method;
use axum::response::{IntoResponse, Response};
use imbolo_runtime::access::Routes;
use imbolo_runtime::input::{Form, FormState, Path};
use imbolo_runtime::page::{Page, Sent, Visit, again, done};
use imbolo_runtime::{Error, ErrorKind, Result};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::Here;
use crate::accounts::{Boxes, ONLY_ADMINISTRATOR, RESOURCES, same};
use crate::delete::DeletePage;
use crate::journal::{self, Action};
use crate::resource::Resource;
use crate::rights::{self, Grid};
use crate::shell::Shell;

const PAGE: &str = RESOURCES[1].page;
const API: &str = RESOURCES[1].api;
/// Une page de l'API contient au plus ce nombre de groupes.
const SIZE: usize = 100;

/// Sert à la création, sans nom, et à la modification.
#[derive(Template)]
#[template(path = "groupe.html")]
struct GroupPage {
    shell: Shell,
    resource: &'static Resource,
    form: FormState,
    grid: Grid,
    name: String,
}

#[derive(Deserialize, Serialize)]
pub(crate) struct Group {
    pub(crate) name: String,
    members: u64,
    permissions: Vec<String>,
}

#[derive(Deserialize)]
struct NewGroup {
    name: String,
}

pub(crate) fn routes() -> Routes<Here> {
    let add = format!("{PAGE}/ajouter");
    let item = format!("{PAGE}/{{name}}");
    let removal = format!("{item}/supprimer");
    Routes::new()
        .page(&add, ONLY_ADMINISTRATOR, new)
        .action(&add, ONLY_ADMINISTRATOR, create)
        .page(&item, ONLY_ADMINISTRATOR, edit)
        .action(&item, ONLY_ADMINISTRATOR, update)
        .page(&removal, ONLY_ADMINISTRATOR, confirm)
        .action(&removal, ONLY_ADMINISTRATOR, delete)
        .merge(journal::group_routes(PAGE))
}

/// Tous les groupes, page après page.
pub(crate) async fn all(here: &Here, visit: &Visit) -> Result<Vec<Group>> {
    let mut groups: Vec<Group> = Vec::new();
    for page in 0.. {
        let path = format!("{API}?page={page}&size={SIZE}");
        let answer = here.admin.0.site.read(visit, &path).await?;
        let found: Vec<Group> = serde_json::from_value(answer.content).unwrap_or_default();
        let is_last = found.len() < SIZE;
        groups.extend(found);
        if is_last {
            break;
        }
    }
    Ok(groups)
}

/// Cherche le groupe dans la liste : un nom inconnu ne devient jamais une adresse de l'API.
pub(crate) async fn find(here: &Here, visit: &Visit, name: &str) -> Result<Group> {
    let mut groups = all(here, visit).await?.into_iter();
    groups
        .find(|group| group.name == name)
        .ok_or_else(|| Error::new(ErrorKind::NotFound, "groupe introuvable"))
}

impl Here {
    async fn group_page(
        &self,
        visit: &Visit,
        shell: Shell,
        form: FormState,
        name: String,
    ) -> Result<GroupPage> {
        let scopes = rights::scopes(&self.admin, visit).await?;
        Ok(GroupPage {
            grid: rights::grid(&scopes, &form, &[]),
            shell,
            resource: self.resource,
            form,
            name,
        })
    }
}

async fn new(State(here): State<Here>, visit: Visit, shell: Shell) -> Result<Page<GroupPage>> {
    let page = here.group_page(&visit, shell, FormState::default(), String::new());
    page.await.map(Page)
}

async fn create(
    State(here): State<Here>,
    visit: Visit,
    shell: Shell,
    Form { state, content }: Form<NewGroup>,
) -> Result<Response> {
    let scopes = rights::scopes(&here.admin, &visit).await?;
    let permissions = rights::chosen(&scopes, &state);
    let created = match content {
        Ok(NewGroup { name }) => {
            let group = Sent::Json(json!({ "name": name, "permissions": permissions }));
            here.admin
                .0
                .site
                .send(&visit, Method::POST, API, group)
                .await
        }
        Err(error) => Err(error),
    };
    match created {
        Ok(_) => {
            let name = state.value("name");
            here.note(&visit, Action::Addition, name, name, &[]).await;
            Ok(done(PAGE, "cree")?.into_response())
        }
        Err(error) => {
            let form = state.clone().refused(error.clone());
            let page = here.group_page(&visit, shell, form, String::new()).await?;
            again(state, error, |_| page)
        }
    }
}

async fn edit(
    State(here): State<Here>,
    Path(name): Path<String>,
    visit: Visit,
    shell: Shell,
) -> Result<Page<GroupPage>> {
    let group = find(&here, &visit, &name).await?;
    let form = FormState::filled(rights::checked(&group.permissions));
    let page = here.group_page(&visit, shell, form, group.name);
    page.await.map(Page)
}

async fn update(
    State(here): State<Here>,
    Path(name): Path<String>,
    visit: Visit,
    Form { state, .. }: Form<Boxes>,
) -> Result<Response> {
    let group = find(&here, &visit, &name).await?;
    let scopes = rights::scopes(&here.admin, &visit).await?;
    let chosen = rights::chosen(&scopes, &state);
    let is_changed = !same(&chosen, &group.permissions);
    let rights = Sent::Json(json!({ "permissions": chosen }));
    let path = format!("{API}/{}/droits", group.name);
    let site = &here.admin.0.site;
    site.send(&visit, Method::PUT, &path, rights).await?;
    if is_changed {
        let name = &group.name;
        here.note(&visit, Action::Change, name, name, &["permissions"])
            .await;
    }
    Ok(done(PAGE, "modifie")?.into_response())
}

async fn confirm(
    State(here): State<Here>,
    Path(name): Path<String>,
    visit: Visit,
    shell: Shell,
) -> Result<Page<DeletePage>> {
    let group = json!(find(&here, &visit, &name).await?);
    let page = DeletePage::new(&here, shell, &group, String::new());
    Ok(Page(page.warning(
        "Ses membres gardent leur compte et perdent aussitôt les droits du groupe.",
    )))
}

async fn delete(
    State(here): State<Here>,
    Path(name): Path<String>,
    visit: Visit,
) -> Result<Response> {
    let group = find(&here, &visit, &name).await?;
    let path = format!("{API}/{}", group.name);
    let site = &here.admin.0.site;
    site.send(&visit, Method::DELETE, &path, Sent::Nothing)
        .await?;
    here.note(&visit, Action::Removal, &group.name, &group.name, &[])
        .await;
    Ok(done(PAGE, "supprime")?.into_response())
}
