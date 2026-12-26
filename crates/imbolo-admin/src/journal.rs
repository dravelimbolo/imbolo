//! Journal : actions notées par les écrans, historique d'un élément et derniers éléments modifiés.
//!
//! Il aide à comprendre : une panne du journal n'annule jamais l'action déjà faite.

use std::fmt::Display;

use askama::Template;
use axum::extract::State;
use axum::http::Method;
use imbolo_runtime::Result;
use imbolo_runtime::access::{ADMINISTRATOR, Access, Routes};
use imbolo_runtime::input::{FormState, Path, Query};
use imbolo_runtime::page::{Frame, List, Page, Sent, Span, Visit};
use imbolo_runtime::time::Instant;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::accounts::{self, JOURNAL};
use crate::resource::Resource;
use crate::shell::Shell;
use crate::{Admin, Here, OPEN, value};

const SIZE: u64 = 20;
/// Derniers éléments proposés à l'accueil.
const RECENT: usize = 4;
/// Actions relues pour les trouver.
const SEARCHED: u64 = 50;

/// Ce qui vient d'être fait.
#[derive(Clone, Copy)]
pub(crate) enum Action {
    Addition,
    Change,
    Removal,
}

impl Action {
    const fn name(self) -> &'static str {
        match self {
            Self::Addition => "ajout",
            Self::Change => "modification",
            Self::Removal => "suppression",
        }
    }
}

/// Action lue dans le journal.
#[derive(Deserialize)]
struct Entry {
    at: Instant,
    email: String,
    action: String,
    resource: String,
    element: String,
    fields: Vec<String>,
}

impl Here {
    /// Note une action réussie. L'API connaît elle-même la personne et le moment.
    pub(crate) async fn note(
        &self,
        visit: &Visit,
        action: Action,
        element: impl Display,
        title: &str,
        fields: &[&str],
    ) {
        let entry = json!({
            "action": action.name(), "resource": self.resource.name,
            "element": element.to_string(), "title": title, "fields": fields,
        });
        let site = &self.admin.0.site;
        let noted = site.send(visit, Method::POST, JOURNAL.api, Sent::Json(entry));
        if let Err(cause) = noted.await {
            tracing::error!(%cause, "action absente du journal");
        }
    }
}

/// Élément modifié récemment par la personne.
pub(crate) struct Recent {
    pub(crate) title: String,
    pub(crate) page: String,
    pub(crate) resource: &'static str,
    pub(crate) icon: &'static str,
    pub(crate) ago: String,
}

/// Derniers éléments que la personne a changés et peut encore ouvrir.
pub(crate) async fn recent(admin: &Admin, visit: &Visit, frame: &Frame) -> Vec<Recent> {
    let path = format!("{}?mine=true&size={SEARCHED}", JOURNAL.api);
    let entries = match admin.0.site.read(visit, &path).await {
        Ok(answer) => serde_json::from_value(answer.content).unwrap_or_default(),
        Err(cause) => {
            tracing::warn!(%cause, "journal illisible");
            Vec::<Entry>::new()
        }
    };
    let mut seen = Vec::new();
    let mut found = Vec::new();
    for entry in entries {
        let key = (entry.resource.clone(), entry.element.clone());
        if found.len() == RECENT {
            break;
        }
        if seen.contains(&key) {
            continue;
        }
        seen.push(key);
        found.extend(open(admin, visit, frame, &entry).await);
    }
    found
}

/// Relit l'élément : il a pu changer de nom, disparaître ou devenir interdit.
async fn open(admin: &Admin, visit: &Visit, frame: &Frame, entry: &Entry) -> Option<Recent> {
    let mut resources = admin.0.resources.iter().chain(accounts::RESOURCES);
    let resource = resources.find(|resource| resource.name == entry.resource)?;
    if entry.action == Action::Removal.name() || !frame.allows(resource.access.read) {
        return None;
    }
    let id: i64 = entry.element.parse().ok()?;
    let path = format!("{}/{id}", resource.api);
    let item = admin.0.site.read(visit, &path).await.ok()?.content;
    let title = value::title(resource, &item);
    let icon = frame.resource_icon(admin.0.settings.icon(resource), resource.title);
    Some(Recent {
        icon: frame.item_icon(&title, icon),
        page: format!("{}/{id}", resource.page),
        resource: resource.title,
        ago: frame.ago(&entry.at),
        title,
    })
}

/// Ligne de l'historique.
struct Line {
    at: String,
    email: String,
    action: String,
    icon: &'static str,
    /// Libellés des champs changés.
    fields: String,
}

#[derive(Template)]
#[template(path = "historique.html")]
struct HistoryPage {
    shell: Shell,
    /// Adresse de l'élément.
    item: String,
    title: String,
    lines: Vec<Line>,
    span: Span,
}

#[derive(Deserialize)]
struct Asked {
    #[serde(default)]
    page: u64,
}

pub(crate) fn routes(page: &str) -> Routes<Here> {
    Routes::new().page(&format!("{page}/{{id}}/historique"), OPEN, history)
}

/// La même adresse pour un groupe, désigné par son nom et réservé à l'administrateur.
pub(crate) fn group_routes(page: &str) -> Routes<Here> {
    let administrator = Access::Role(ADMINISTRATOR);
    Routes::new().page(&format!("{page}/{{name}}/historique"), administrator, group)
}

async fn history(
    State(here): State<Here>,
    Path(id): Path<i64>,
    Query(asked): Query<Asked>,
    visit: Visit,
    shell: Shell,
) -> Result<Page<HistoryPage>> {
    let item = here.item(&visit, id).await?;
    here.history(&visit, shell, &item, asked.page).await
}

async fn group(
    State(here): State<Here>,
    Path(name): Path<String>,
    Query(asked): Query<Asked>,
    visit: Visit,
    shell: Shell,
) -> Result<Page<HistoryPage>> {
    let item = json!(crate::groups::find(&here, &visit, &name).await?);
    here.history(&visit, shell, &item, asked.page).await
}

impl Here {
    async fn history(
        &self,
        visit: &Visit,
        shell: Shell,
        item: &Value,
        page: u64,
    ) -> Result<Page<HistoryPage>> {
        let resource = self.resource;
        let key = value::key(item);
        let query = [
            ("resource", resource.name.to_owned()),
            ("element", key.clone()),
            ("page", page.to_string()),
            ("size", SIZE.to_string()),
        ];
        let query = serde_urlencoded::to_string(query).unwrap_or_default();
        let path = format!("{}?{query}", JOURNAL.api);
        let answer = self.admin.0.site.read(visit, &path).await?;
        let entries: Vec<Entry> = serde_json::from_value(answer.content).unwrap_or_default();
        let place = format!("{}/{key}", resource.page);
        // Une adresse relative : les autres pages sont celles du même élément.
        let list = List::new("historique", &[], FormState::default());
        Ok(Page(HistoryPage {
            title: value::title(resource, item),
            span: Span::new(&list, page, SIZE, entries.len() as u64, answer.total),
            lines: entries
                .iter()
                .map(|entry| line(resource, &shell.frame, entry))
                .collect(),
            item: place,
            shell,
        }))
    }
}

/// Même règle que l'API : le droit `voir`, ou un autre droit si chacun lit la ressource.
pub(crate) fn is_readable(resource: &Resource, frame: &Frame) -> bool {
    let can = |action: &str| frame.can(&format!("{}.{action}", resource.name));
    let is_open = resource.access.read == Access::Public;
    can("voir") || is_open && ["ajouter", "modifier", "supprimer"].into_iter().any(can)
}

/// Remplace le nom de la ressource par son titre, et rend la page de l'élément s'il existe encore.
pub(crate) fn present(admin: &Admin, frame: &Frame, entry: &mut Value) -> String {
    let name = entry["resource"].as_str().unwrap_or_default();
    let mut resources = admin.0.resources.iter().chain(accounts::RESOURCES);
    let Some(resource) = resources.find(|resource| resource.name == name) else {
        return String::new();
    };
    entry["resource"] = frame.t(resource.title).into();
    if entry["action"] == Action::Removal.name() {
        return String::new();
    }
    let element = entry["element"].as_str().unwrap_or_default();
    format!("{}/{element}", resource.page)
}

fn line(resource: &Resource, frame: &Frame, entry: &Entry) -> Line {
    let label = |name: &String| match (resource.field(name), name.as_str()) {
        (Some(field), _) => frame.t(field.label),
        (None, "permissions") => frame.t("Droits"),
        (None, _) => name.clone(),
    };
    let labels: Vec<_> = entry.fields.iter().map(label).collect();
    Line {
        at: frame.shown(entry.at),
        email: entry.email.clone(),
        action: frame.choice(entry.action.as_str()),
        icon: icon(&entry.action),
        fields: labels.join(", "),
    }
}

fn icon(action: &str) -> &'static str {
    match action {
        "ajout" => "plus",
        "suppression" => "trash-2",
        _ => "pencil",
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use imbolo_runtime::access::Identity;

    use super::*;

    #[test]
    fn une_ressource_lue_par_tous_montre_son_historique_a_qui_y_travaille() {
        let frame = |permission: &str| {
            let mut frame = Frame::default();
            frame.visitor = Some(Identity {
                id: 1,
                roles: Vec::new(),
                permissions: vec![permission.to_owned()],
            });
            frame
        };
        let mut resource = JOURNAL;
        resource.name = "catalogue.produits";
        for (read, permission, expected) in [
            (Access::Public, "catalogue.produits.modifier", true),
            (Access::Public, "catalogue.categories.modifier", false),
            (OPEN, "catalogue.produits.modifier", false),
            (OPEN, "catalogue.produits.voir", true),
        ] {
            resource.access.read = read;
            let found = is_readable(&resource, &frame(permission));
            assert_eq!(found, expected, "{permission}");
        }
    }
}
