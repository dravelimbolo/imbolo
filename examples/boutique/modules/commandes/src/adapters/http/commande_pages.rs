//! Commandes reçues, pour les personnes autorisées.

use std::sync::Arc;

use askama::Template;
use axum::extract::State;
use imbolo_runtime::Result;
use imbolo_runtime::access::Routes;
use imbolo_runtime::input::{Criteria, FormState, Path};
use imbolo_runtime::page::{Frame, List, Page, Span};

use super::commande::{CommandeQuery, READ};
use crate::application::commande::CommandeService;
use crate::domain::commande::Commande;

/// Chemin des pages dans le module.
pub const PATH: &str = "/pages/commandes";
/// Titre de la liste. Le menu le reprend après `fw generate wiring`.
pub const TITLE: &str = "Commandes";
/// Dessin de la rubrique : un nom de la planche, ou rien pour le choisir d'après le titre.
pub const ICON: &str = "";

const LIST: &str = "/commandes/pages/commandes";
const PAGE_SIZE: u64 = 20;
/// Paramètres qui réduisent la liste. Ses liens les conservent.
const FILTERS: &[&str] = &["search"];

type Service = State<Arc<CommandeService>>;

#[derive(Template)]
#[template(path = "commande/liste.html")]
struct ListPage {
    frame: Frame,
    list: List,
    form: FormState,
    items: Vec<Commande>,
    page: u64,
    pages: u64,
    span: Span,
}

/// Un élément, avec tous ses champs.
#[derive(Template)]
#[template(path = "commande/fiche.html")]
struct SheetPage {
    frame: Frame,
    item: Commande,
}

pub fn routes(service: Arc<CommandeService>) -> Routes {
    Routes::new()
        .page("/", READ, list)
        .page("/{id}/fiche", READ, sheet)
        .with_state(service)
}

async fn list(
    State(service): Service,
    frame: Frame,
    Criteria {
        state: form,
        content,
    }: Criteria<CommandeQuery>,
) -> Result<Page<ListPage>> {
    let query = content?;
    let page = query.page;
    let search = query.criteria()?;
    let items = service.list(&search, page, PAGE_SIZE).await?;
    let total = service.count(&search).await?;
    let pages = total.div_ceil(PAGE_SIZE);
    let list = List::new(LIST, FILTERS, form.clone());
    let span = Span::new(&list, page, PAGE_SIZE, items.len() as u64, Some(total));
    Ok(Page(ListPage {
        list,
        frame,
        form,
        items,
        page,
        pages,
        span,
    }))
}

async fn sheet(
    State(service): Service,
    frame: Frame,
    Path(id): Path<i64>,
) -> Result<Page<SheetPage>> {
    let item = service.find(id).await?;
    Ok(Page(SheetPage { frame, item }))
}
