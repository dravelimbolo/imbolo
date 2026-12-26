//! Pages de Categorie. Validation et droits sont ceux de l'API.

use std::sync::Arc;

use askama::Template;
use axum::extract::State;
use axum::response::{IntoResponse, Redirect, Response};
use imbolo_runtime::Result;
use imbolo_runtime::access::Routes;
use imbolo_runtime::input::{Criteria, Form, FormState, Path};
use imbolo_runtime::page::{Frame, List, Page, Span, again, done};

use super::categorie::{CREATE, CategorieQuery, CategorieRequest, DELETE, READ, UPDATE};
use crate::application::categorie::CategorieService;
use crate::domain::categorie::{Categorie, CategorieContent};

/// Chemin des pages dans le module.
pub const PATH: &str = "/pages/categories";
/// Titre de la liste. Le menu le reprend après `fw generate wiring`.
pub const TITLE: &str = "Catégories";
/// Dessin de la rubrique : un nom de la planche, ou rien pour le choisir d'après le titre.
pub const ICON: &str = "";

const LIST: &str = "/catalogue/pages/categories";
const PAGE_SIZE: u64 = 20;
/// Paramètres qui réduisent la liste. Ses liens les conservent.
const FILTERS: &[&str] = &["search"];

type Service = State<Arc<CategorieService>>;

#[derive(Template)]
#[template(path = "categorie/liste.html")]
struct ListPage {
    frame: Frame,
    list: List,
    form: FormState,
    items: Vec<Categorie>,
    page: u64,
    pages: u64,
    span: Span,
    can_create: bool,
}

/// Un élément, avec tous ses champs.
#[derive(Template)]
#[template(path = "categorie/fiche.html")]
struct SheetPage {
    frame: Frame,
    item: Categorie,
    can_update: bool,
    can_delete: bool,
}

/// Sert à la création, sans identifiant, et à la modification.
#[derive(Template)]
#[template(path = "categorie/formulaire.html")]
struct FormPage {
    frame: Frame,
    form: FormState,
    id: Option<i64>,
}

impl FormPage {
    fn new(frame: Frame, form: FormState, id: Option<i64>) -> Self {
        Self { frame, form, id }
    }
}

#[derive(Template)]
#[template(path = "categorie/suppression.html")]
struct DeletePage {
    frame: Frame,
    item: Categorie,
}

pub fn routes(service: Arc<CategorieService>) -> Routes {
    Routes::new()
        .page("/", READ, list)
        .action("/", CREATE, create)
        .page("/ajout", CREATE, create_page)
        .page("/{id}", UPDATE, update_page)
        .action("/{id}", UPDATE, update)
        .page("/{id}/fiche", READ, sheet)
        .page("/{id}/suppression", DELETE, delete_page)
        .action("/{id}/suppression", DELETE, delete)
        .with_state(service)
}

async fn list(
    State(service): Service,
    frame: Frame,
    Criteria {
        state: form,
        content,
    }: Criteria<CategorieQuery>,
) -> Result<Page<ListPage>> {
    let query = content?;
    let page = query.page;
    let search = query.criteria()?;
    let items = service.list(&search, page, PAGE_SIZE).await?;
    let total = service.count(&search).await?;
    let pages = total.div_ceil(PAGE_SIZE);
    let can_create = frame.allows(CREATE);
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
        can_create,
    }))
}

async fn sheet(
    State(service): Service,
    frame: Frame,
    Path(id): Path<i64>,
) -> Result<Page<SheetPage>> {
    let item = service.find(id).await?;
    Ok(Page(SheetPage {
        can_update: frame.allows(UPDATE),
        can_delete: frame.allows(DELETE),
        frame,
        item,
    }))
}

async fn create_page(frame: Frame) -> Page<FormPage> {
    Page(FormPage::new(frame, FormState::default(), None))
}

async fn create(
    State(service): Service,
    frame: Frame,
    Form { state, content }: Form<CategorieRequest>,
) -> Result<Response> {
    let saved = match content {
        Ok(request) => service.create(request.into()).await,
        Err(error) => Err(error),
    };
    match saved {
        Ok(_) => Ok(done(LIST, "cree")?.into_response()),
        Err(error) => again(state, error, |form| FormPage::new(frame, form, None)),
    }
}

async fn update_page(
    State(service): Service,
    frame: Frame,
    Path(id): Path<i64>,
) -> Result<Page<FormPage>> {
    let form = fill(service.find(id).await?.content);
    Ok(Page(FormPage::new(frame, form, Some(id))))
}

async fn update(
    State(service): Service,
    frame: Frame,
    Path(id): Path<i64>,
    Form { state, content }: Form<CategorieRequest>,
) -> Result<Response> {
    let saved = match content {
        Ok(request) => service.update(id, request.into()).await,
        Err(error) => Err(error),
    };
    match saved {
        Ok(_) => Ok(done(LIST, "modifie")?.into_response()),
        Err(error) => again(state, error, |form| FormPage::new(frame, form, Some(id))),
    }
}

async fn delete_page(
    State(service): Service,
    frame: Frame,
    Path(id): Path<i64>,
) -> Result<Page<DeletePage>> {
    let item = service.find(id).await?;
    Ok(Page(DeletePage { frame, item }))
}

async fn delete(State(service): Service, Path(id): Path<i64>) -> Result<Redirect> {
    service.delete(id).await?;
    done(LIST, "supprime")
}

/// Valeurs enregistrées, telles que le formulaire les affiche.
fn fill(content: CategorieContent) -> FormState {
    FormState::filled([("nom", content.nom)])
}
