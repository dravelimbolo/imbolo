//! Liste d'une ressource : recherche, filtres, ordre et pages.

use askama::Template;
use axum::extract::{RawQuery, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use imbolo_runtime::access::Routes;
use imbolo_runtime::file::FileInfo;
use imbolo_runtime::input::FormState;
use imbolo_runtime::page::{Frame, List, Page, Span, Visit};
use imbolo_runtime::{Error, ErrorKind, Result};
use serde_json::Value;

use crate::accounts::{GROUPS, JOURNAL};
use crate::file::Attached;
use crate::input::Input;
use crate::resource::{Field, Kind, Resource};
use crate::shell::Shell;
use crate::value::{self, Cell, Reader};
use crate::{Admin, Here, OPEN, change, journal};

const SIZE: u64 = 20;
/// Colonnes d'une liste montrée en tuiles.
const SHORT: usize = 2;

#[derive(Template)]
#[template(path = "liste.html")]
struct ListPage {
    shell: Shell,
    resource: &'static Resource,
    icon: &'static str,
    list: List,
    columns: Vec<&'static Field>,
    filters: Vec<Input>,
    rows: Vec<Row>,
    span: Span,
    can_add: bool,
    can_edit: bool,
    /// Vrai si plusieurs lignes peuvent changer ensemble.
    can_change: bool,
    /// Vrai si plusieurs lignes peuvent être supprimées ensemble.
    can_remove: bool,
    /// Vrai pour un nom et une valeur au plus : un tableau serait presque vide.
    is_short: bool,
    /// Vrai si une ligne montre une image.
    has_images: bool,
    /// Raison pour laquelle la liste ne s'affiche pas, vide sinon.
    problem: String,
}

struct Row {
    /// Identifiant, pour une action sur plusieurs lignes.
    key: String,
    /// Adresse de l'élément, vide s'il n'existe plus.
    page: String,
    title: String,
    /// Adresse de son image, vide sinon.
    image: String,
    cells: Vec<Cell>,
}

pub(crate) fn routes(page: &str) -> Routes<Here> {
    Routes::new().page(page, OPEN, list)
}

async fn list(
    State(here): State<Here>,
    RawQuery(query): RawQuery,
    visit: Visit,
    shell: Shell,
) -> Result<Response> {
    let Here { admin, resource } = here;
    let list = List::new(
        resource.page,
        resource.criteria,
        criteria(resource, query.as_deref()),
    );
    let page = list.form.value("page").parse().unwrap_or(0);
    let answer = admin
        .0
        .site
        .read(&visit, &address(resource, &list.form, page))
        .await;
    let (items, total, problem) = match answer {
        Ok(answer) => (answer.content, answer.total, String::new()),
        Err(Error {
            kind: ErrorKind::Unavailable | ErrorKind::Invalid,
            message,
            ..
        }) => (Value::Null, None, message),
        Err(error) => return Err(error),
    };
    let columns = admin.0.settings.columns(resource);
    let icon = shell
        .frame
        .resource_icon(admin.0.settings.icon(resource), resource.title);
    let rows = rows(&admin, resource, &columns, &shell.frame, items);
    let mut filters = Vec::new();
    for field in resource.filters() {
        // Un filtre sans ses choix est inutile, mais la liste reste lisible.
        let input = Input::read(&admin, resource, field, &list.form, &visit, &shell.frame).await;
        filters.extend(input);
    }
    let is_available = problem.is_empty();
    let page = Page(ListPage {
        icon,
        is_short: is_short(&columns, &rows),
        can_add: shell.frame.allows(resource.access.create) && resource.unknown().is_none(),
        can_edit: shell.frame.allows(resource.access.update) && resource.unknown().is_none(),
        can_change: change::is_possible(resource, &shell.frame) && !rows.is_empty(),
        can_remove: shell.frame.allows(resource.access.delete)
            && resource.name != GROUPS.name
            && !rows.is_empty(),
        has_images: rows.iter().any(|row| !row.image.is_empty()),
        span: Span::new(&list, page, SIZE, rows.len() as u64, total),
        shell,
        resource,
        list,
        columns,
        filters,
        rows,
        problem,
    });
    let status = match is_available {
        true => StatusCode::OK,
        false => StatusCode::SERVICE_UNAVAILABLE,
    };
    Ok((status, page).into_response())
}

/// Des images, plusieurs colonnes ou une longue adresse gardent leur tableau.
fn is_short(columns: &[&Field], rows: &[Row]) -> bool {
    let is_named = columns
        .first()
        .is_some_and(|field| !matches!(field.kind, Kind::Email | Kind::Url));
    is_named && columns.len() <= SHORT && rows.iter().all(|row| row.image.is_empty())
}

fn rows(
    admin: &Admin,
    resource: &Resource,
    columns: &[&'static Field],
    frame: &Frame,
    items: Value,
) -> Vec<Row> {
    let Value::Array(items) = items else {
        return Vec::new();
    };
    let reader = admin.0.settings.reader(resource, frame);
    let is_journal = resource.name == JOURNAL.name;
    let rows = items.into_iter().map(|mut item| {
        let place = is_journal.then(|| journal::present(admin, frame, &mut item));
        let row = row(resource, columns, &item, &reader);
        Row {
            page: place.unwrap_or(row.page),
            ..row
        }
    });
    rows.collect()
}

fn row(resource: &Resource, columns: &[&'static Field], item: &Value, reader: &Reader<'_>) -> Row {
    let files = item["id"]
        .as_i64()
        .map(|id| Attached::all(resource, id, item));
    let mut files = files.into_iter().flatten();
    let image = files.find(|file| file.info.as_ref().is_some_and(FileInfo::is_image));
    Row {
        image: image.map_or_else(String::new, |file| file.content),
        page: format!("{}/{}", resource.page, value::key(item)),
        key: value::key(item),
        title: value::title(resource, item),
        cells: columns
            .iter()
            .map(|field| reader.cell(field, item))
            .collect(),
    }
}

/// Garde les paramètres connus de la ressource. L'ordre est vérifié : il vient d'une adresse.
fn criteria(resource: &Resource, query: Option<&str>) -> FormState {
    let pairs: Vec<(String, String)> =
        serde_urlencoded::from_str(query.unwrap_or_default()).unwrap_or_default();
    let is_known = |name: &str, text: &str| match name {
        "page" => true,
        "sort" => resource.sorts.contains(&text.trim_start_matches('-')),
        _ => resource.criteria.contains(&name),
    };
    let pairs = pairs.into_iter();
    FormState::filled(pairs.filter(|(name, text)| !text.trim().is_empty() && is_known(name, text)))
}

fn address(resource: &Resource, form: &FormState, page: u64) -> String {
    let (page, size) = (page.to_string(), SIZE.to_string());
    let names = resource.criteria.iter().copied().chain(["sort"]);
    let pairs = names.map(|name| (name, form.value(name)));
    let pairs = pairs.chain([("page", page.as_str()), ("size", size.as_str())]);
    let pairs: Vec<_> = pairs.filter(|(_, text)| !text.is_empty()).collect();
    let query = serde_urlencoded::to_string(pairs).unwrap_or_default();
    format!("{}?{query}", resource.api)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::resource::SEARCH;
    use crate::tests_support::RESOURCE;

    #[test]
    fn ne_transmet_que_les_parametres_connus() {
        let resource = Resource {
            sorts: &["nom"],
            criteria: &[SEARCH, "etat"],
            ..RESOURCE
        };
        let query = "search=l%27%C3%A9t%C3%A9&etat=&secret=1&sort=-mot_de_passe&size=9999";
        let form = criteria(&resource, Some(query));
        assert_eq!(
            address(&resource, &form, 2),
            "/catalogue/produits?search=l%27%C3%A9t%C3%A9&page=2&size=20"
        );
        let form = criteria(&resource, Some("sort=-nom"));
        assert_eq!(form.value("sort"), "-nom");
    }
}
