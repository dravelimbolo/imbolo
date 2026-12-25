//! Liste d'une ressource : recherche, filtres, ordre et pages.

use askama::Template;
use axum::extract::{RawQuery, State};
use axum::response::{IntoResponse, Response};
use imbolo_runtime::access::Routes;
use imbolo_runtime::file::FileInfo;
use imbolo_runtime::input::FormState;
use imbolo_runtime::page::{List, Page, Visit};
use imbolo_runtime::{Error, ErrorKind, Result};
use serde_json::Value;

use crate::file::Attached;
use crate::input::Input;
use crate::resource::{Field, Resource};
use crate::shell::Shell;
use crate::value::{self, Cell, Reader};
use crate::{Here, OPEN};

const SIZE: u64 = 20;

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
    /// Vrai si une ligne montre une image.
    has_images: bool,
    /// Raison pour laquelle la liste ne s'affiche pas, vide sinon.
    problem: String,
}

struct Row {
    page: String,
    title: String,
    /// Adresse de son image, vide sinon.
    image: String,
    cells: Vec<Cell>,
}

/// Éléments montrés parmi tous ceux trouvés, avec les autres pages.
struct Span {
    total: Option<u64>,
    first: u64,
    last: u64,
    page: u64,
    /// Adresses des pages voisines, vides s'il n'y en a pas.
    previous: String,
    next: String,
    links: Vec<Step>,
}

/// Page proposée. Sans adresse, elle marque un saut.
struct Step {
    number: u64,
    address: String,
    is_current: bool,
}

impl Span {
    fn new(list: &List, page: u64, shown: u64, total: Option<u64>) -> Self {
        let first = page.saturating_mul(SIZE);
        let last = first.saturating_add(shown);
        let has_next = total.map_or(shown == SIZE, |total| last < total);
        let count = total.map_or(0, |total| total.div_ceil(SIZE));
        let links = pages(page, count).into_iter().map(|found| Step {
            number: found.map_or(0, |number| number + 1),
            address: found.map_or_else(String::new, |number| list.at(number)),
            is_current: found == Some(page),
        });
        let near = |page: Option<u64>| page.map_or_else(String::new, |page| list.at(page));
        Self {
            total,
            first: first.saturating_add(1),
            last,
            page,
            previous: near(page.checked_sub(1)),
            next: near(page.checked_add(1).filter(|_| has_next)),
            links: links.collect(),
        }
    }

    /// Vide si la liste n'annonce pas son total.
    fn text(&self) -> String {
        let text = |total| format!("{} à {} sur {total}", self.first, self.last);
        self.total.map(text).unwrap_or_default()
    }

    fn is_alone(&self) -> bool {
        self.previous.is_empty() && self.next.is_empty()
    }
}

/// Pages proposées : la première, la dernière et celles autour. `None` marque un saut.
fn pages(page: u64, count: u64) -> Vec<Option<u64>> {
    let mut found: Vec<Option<u64>> = Vec::new();
    let near = page.saturating_sub(1)..page.saturating_add(2).min(count);
    let mut wanted: Vec<_> = near.chain([0, count.saturating_sub(1)]).collect();
    wanted.sort_unstable();
    wanted.dedup();
    for number in wanted.into_iter().filter(|number| *number < count) {
        let last = found.last().copied().flatten();
        match last {
            Some(last) if number == last + 2 => found.push(Some(last + 1)),
            Some(last) if number > last + 2 => found.push(None),
            _ => {}
        }
        found.push(Some(number));
    }
    found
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
    let empty = Vec::new();
    let items = items.as_array().unwrap_or(&empty);
    let reader = admin.0.settings.reader(resource, &shell.frame);
    let rows: Vec<_> = items
        .iter()
        .map(|item| row(resource, &columns, item, &reader))
        .collect();
    let mut filters = Vec::new();
    for field in resource.filters() {
        // Un filtre sans ses choix est inutile, mais la liste reste lisible.
        let input = Input::read(&admin, resource, field, &list.form, &visit, &shell.frame).await;
        filters.extend(input);
    }
    let is_available = problem.is_empty();
    let page = Page(ListPage {
        icon: admin.0.settings.icon(resource).id(),
        can_add: shell.frame.allows(resource.access.create) && resource.unknown().is_none(),
        can_edit: shell.frame.allows(resource.access.update) && resource.unknown().is_none(),
        has_images: rows.iter().any(|row| !row.image.is_empty()),
        span: Span::new(&list, page, rows.len() as u64, total),
        shell,
        resource,
        list,
        columns,
        filters,
        rows,
        problem,
    });
    let status = if is_available {
        axum::http::StatusCode::OK
    } else {
        axum::http::StatusCode::SERVICE_UNAVAILABLE
    };
    Ok((status, page).into_response())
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
    fn propose_les_pages_utiles() {
        let shown = |page, count| {
            let pages = pages(page, count).into_iter();
            let texts = pages.map(|page| page.map_or("…".to_owned(), |page| page.to_string()));
            texts.collect::<Vec<_>>().join(" ")
        };
        assert_eq!(shown(0, 0), "");
        assert_eq!(shown(0, 1), "0");
        assert_eq!(shown(0, 9), "0 1 … 8");
        assert_eq!(shown(2, 9), "0 1 2 3 … 8");
        assert_eq!(shown(5, 9), "0 … 4 5 6 7 8");
        assert_eq!(shown(400, 9), "0 … 8");
    }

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
