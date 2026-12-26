//! Comptes et leurs droits, réservés à l'administrateur.
//!
//! Leurs listes sont celles des ressources. L'API des comptes garde toutes les règles.

use askama::Template;
use axum::extract::State;
use axum::http::Method;
use axum::response::{IntoResponse, Response};
use imbolo_runtime::access::{ADMINISTRATOR, Access, Routes};
use imbolo_runtime::input::{Form, FormState, Path};
use imbolo_runtime::page::{Page, Sent, Visit, again, done};
use imbolo_runtime::{Error, ErrorKind, Result};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::journal::Action;
use crate::resource::{Field, Kind, Resource, Rules, SEARCH};
use crate::rights::{self, Grid};
use crate::shell::Shell;
use crate::{Here, Icon, Settings, bulk, delete, groups, journal};

pub(crate) const ONLY_ADMINISTRATOR: Access = Access::Role(ADMINISTRATOR);
const RULES: Rules = Rules {
    read: ONLY_ADMINISTRATOR,
    create: ONLY_ADMINISTRATOR,
    update: ONLY_ADMINISTRATOR,
    delete: ONLY_ADMINISTRATOR,
};
/// `auth` est réservé aux comptes : aucune ressource du projet ne prend ces adresses.
pub(crate) const ACCOUNTS: Resource = Resource {
    name: "auth.comptes",
    group: "Comptes et droits",
    title: "Comptes",
    page: "/administration/auth/comptes",
    api: "/auth/comptes",
    access: RULES,
    fields: &[
        field("email", "Adresse électronique", Kind::Email),
        field("roles", "Groupes", Kind::Text),
    ],
    sorts: &[],
    criteria: &[SEARCH],
};
pub(crate) const GROUPS: Resource = Resource {
    name: "auth.groupes",
    title: "Groupes",
    page: "/administration/auth/groupes",
    api: "/auth/groupes",
    fields: &[
        field("name", "Nom du groupe", Kind::Slug),
        field("members", "Membres", Kind::Integer),
    ],
    ..ACCOUNTS
};
/// Le code n'écrit dans le journal qu'après une action : aucun écran ne le modifie.
pub(crate) const JOURNAL: Resource = Resource {
    name: "auth.journal",
    title: "Journal",
    page: "/administration/auth/journal",
    api: "/auth/journal",
    access: Rules {
        create: Access::Nobody,
        update: Access::Nobody,
        delete: Access::Nobody,
        ..RULES
    },
    fields: &[
        field("title", "Élément", Kind::Text),
        field("resource", "Rubrique", Kind::Text),
        field(
            "action",
            "Action",
            Kind::Choice(&["ajout", "modification", "suppression"]),
        ),
        field("email", "Personne", Kind::Email),
        field("at", "Moment", Kind::Instant),
    ],
    criteria: &[SEARCH, "action"],
    ..ACCOUNTS
};
pub(crate) const RESOURCES: &[Resource] = &[ACCOUNTS, GROUPS, JOURNAL];

const fn field(name: &'static str, label: &'static str, kind: Kind) -> Field {
    Field {
        name,
        label,
        hint: "",
        initial: "",
        kind,
        is_required: true,
        minimum: None,
        maximum: None,
    }
}

pub(crate) fn present(settings: Settings) -> Settings {
    settings
        .resource(ACCOUNTS.name, |accounts| accounts.icon(Icon::User))
        .resource(GROUPS.name, |groups| groups.icon(Icon::Group))
        .resource(JOURNAL.name, |journal| journal.icon(Icon::History))
}

#[derive(Template)]
#[template(path = "compte_nouveau.html")]
struct NewPage {
    shell: Shell,
    resource: &'static Resource,
    form: FormState,
    /// Vrai si la personne reçoit un lien pour choisir son mot de passe.
    by_message: bool,
}

/// Groupes et droits d'un compte.
#[derive(Template)]
#[template(path = "compte.html")]
struct AccountPage {
    shell: Shell,
    resource: &'static Resource,
    form: FormState,
    account: Account,
    /// Nom du champ, puis nom du rôle.
    roles: Vec<(String, String)>,
    grid: Grid,
}

#[derive(Deserialize)]
struct Account {
    id: i64,
    email: String,
    roles: Vec<String>,
    /// Droits de toute origine.
    permissions: Vec<String>,
    direct_permissions: Vec<String>,
}

/// Ce type contient un mot de passe : il n'est pas affichable.
#[derive(Deserialize)]
struct NewAccount {
    email: String,
    password: Option<String>,
}

/// Les cases sont lues par leur nom.
#[derive(Deserialize)]
pub(crate) struct Boxes {}

pub(crate) fn routes() -> Routes<Here> {
    let add = format!("{}/ajouter", ACCOUNTS.page);
    let item = format!("{}/{{id}}", ACCOUNTS.page);
    Routes::new()
        .page(&add, ONLY_ADMINISTRATOR, new)
        .action(&add, ONLY_ADMINISTRATOR, create)
        .page(&item, ONLY_ADMINISTRATOR, edit)
        .action(&item, ONLY_ADMINISTRATOR, update)
        .merge(delete::routes(ACCOUNTS.page))
        .merge(bulk::routes(ACCOUNTS.page))
        .merge(journal::routes(ACCOUNTS.page))
}

async fn by_message(here: &Here, visit: &Visit) -> Result<bool> {
    let answer = here.admin.0.site.read(visit, "/auth/inscription").await?;
    Ok(answer.content["by_message"] == true)
}

async fn new(State(here): State<Here>, visit: Visit, shell: Shell) -> Result<Page<NewPage>> {
    Ok(Page(NewPage {
        by_message: by_message(&here, &visit).await?,
        shell,
        resource: here.resource,
        form: FormState::default(),
    }))
}

/// La page du nouveau compte s'ouvre ensuite, pour lui donner ses groupes.
async fn create(
    State(here): State<Here>,
    visit: Visit,
    shell: Shell,
    Form { state, content }: Form<NewAccount>,
) -> Result<Response> {
    let email = state.value("email").trim().to_lowercase();
    let created = match content {
        Ok(NewAccount { email, password }) => {
            let account = Sent::Json(json!({ "email": email, "password": password }));
            let site = &here.admin.0.site;
            site.send(&visit, Method::POST, ACCOUNTS.api, account).await
        }
        Err(error) => Err(error),
    };
    match created {
        Ok(answer) => {
            let id = &answer.content["id"];
            here.note(&visit, Action::Addition, id, &email, &[]).await;
            let page = format!("{}/{id}", ACCOUNTS.page);
            Ok(done(&page, "cree")?.into_response())
        }
        Err(error) => {
            let by_message = by_message(&here, &visit).await?;
            again(state, error, |form| NewPage {
                shell,
                resource: here.resource,
                form,
                by_message,
            })
        }
    }
}

/// L'administration, les groupes, puis les rôles sans groupe que ce compte porte déjà.
///
/// Sans ces derniers, enregistrer la page les retirerait.
async fn roles(here: &Here, visit: &Visit, account: &Account) -> Result<Vec<(String, String)>> {
    let groups = groups::all(here, visit).await?.into_iter();
    let groups = groups.map(|group| group.name);
    let mut names: Vec<_> = groups.chain(account.roles.iter().cloned()).collect();
    names.sort_unstable();
    names.dedup();
    names.retain(|name| name != ADMINISTRATOR);
    names.insert(0, ADMINISTRATOR.to_owned());
    let fields = names.into_iter().map(|name| (field_of(&name), name));
    Ok(fields.collect())
}

fn field_of(role: &str) -> String {
    format!("role:{role}")
}

impl Here {
    async fn account(&self, visit: &Visit, id: i64) -> Result<Account> {
        let account = self.item(visit, id).await?;
        serde_json::from_value(account).map_err(|cause| {
            tracing::error!(%cause, "compte illisible");
            Error::new(ErrorKind::Unavailable, "ce compte ne peut pas être lu")
        })
    }

    async fn account_page(
        &self,
        visit: &Visit,
        shell: Shell,
        account: Account,
        form: FormState,
    ) -> Result<AccountPage> {
        let direct = &account.direct_permissions;
        let inherited = account.permissions.iter();
        let inherited = inherited.filter(|permission| !direct.contains(permission));
        let inherited: Vec<_> = inherited.cloned().collect();
        let scopes = rights::scopes(&self.admin, visit).await?;
        Ok(AccountPage {
            roles: roles(self, visit, &account).await?,
            grid: rights::grid(&scopes, &form, &inherited),
            shell,
            resource: self.resource,
            form,
            account,
        })
    }
}

async fn edit(
    State(here): State<Here>,
    Path(id): Path<i64>,
    visit: Visit,
    shell: Shell,
) -> Result<Page<AccountPage>> {
    let account = here.account(&visit, id).await?;
    let roles = account.roles.iter().map(|role| (field_of(role), "on"));
    let form = FormState::filled(roles.chain(rights::checked(&account.direct_permissions)));
    let page = here.account_page(&visit, shell, account, form).await?;
    Ok(Page(page))
}

async fn update(
    State(here): State<Here>,
    Path(id): Path<i64>,
    visit: Visit,
    shell: Shell,
    Form { state, .. }: Form<Boxes>,
) -> Result<Response> {
    let account = here.account(&visit, id).await?;
    let roles = roles(&here, &visit, &account).await?.into_iter();
    let roles = roles.filter(|(field, _)| state.is_checked(field));
    let roles: Vec<_> = roles.map(|(_, role)| role).collect();
    let scopes = rights::scopes(&here.admin, &visit).await?;
    let permissions = rights::chosen(&scopes, &state);
    let put = async |part: &str, content: Value| {
        let path = format!("{}/{id}/{part}", ACCOUNTS.api);
        let site = &here.admin.0.site;
        site.send(&visit, Method::PUT, &path, Sent::Json(content))
            .await
    };
    // Les rôles passent d'abord : un refus laisse le compte comme il était.
    let saved = match put("roles", json!({ "roles": roles })).await {
        Ok(_) => put("droits", json!({ "permissions": permissions })).await,
        Err(error) => Err(error),
    };
    match saved {
        Ok(_) => {
            let changes = [
                ("roles", !same(&roles, &account.roles)),
                (
                    "permissions",
                    !same(&permissions, &account.direct_permissions),
                ),
            ];
            let changes = changes.iter().filter(|(_, is_changed)| *is_changed);
            let fields: Vec<_> = changes.map(|(name, _)| *name).collect();
            if !fields.is_empty() {
                here.note(&visit, Action::Change, id, &account.email, &fields)
                    .await;
            }
            Ok(done(ACCOUNTS.page, "modifie")?.into_response())
        }
        Err(error) => {
            let form = state.clone().refused(error.clone());
            let page = here.account_page(&visit, shell, account, form).await?;
            again(state, error, |_| page)
        }
    }
}

/// Compare sans tenir compte de l'ordre.
pub(crate) fn same(one: &[String], other: &[String]) -> bool {
    one.len() == other.len() && one.iter().all(|text| other.contains(text))
}
