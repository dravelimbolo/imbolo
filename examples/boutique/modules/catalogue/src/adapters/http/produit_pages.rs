//! Pages de Produit. Validation et droits sont ceux de l'API.

use std::sync::Arc;

use askama::Template;
use axum::extract::{Query, State};
use axum::response::{IntoResponse, Redirect, Response};
use imbolo_runtime::Result;
use imbolo_runtime::access::Routes;
use imbolo_runtime::input::{Choice, Criteria, Form, FormState, Path};
use imbolo_runtime::page::{Frame, List, Page, Span, again, done};

use super::basket::{Basket, Wish};
use super::produit::{CREATE, DELETE, ProduitQuery, ProduitRequest, READ, UPDATE};
use crate::application::produit::ProduitService;
use crate::domain::produit::{Produit, ProduitContent};

/// Chemin des pages dans le module.
pub const PATH: &str = "/pages/produits";
/// Titre de la liste. Le menu le reprend après `fw generate wiring`.
pub const TITLE: &str = "Produits";
/// Dessin de la rubrique : un nom de la planche, ou rien pour le choisir d'après le titre.
pub const ICON: &str = "";

const LIST: &str = "/catalogue/pages/produits";
const PAGE_SIZE: u64 = 20;
/// Paramètres qui réduisent la liste. Ses liens les conservent.
const FILTERS: &[&str] = &["search", "etat", "categorie_id", "etiquettes_ids"];

type Service = State<Arc<ProduitService>>;

#[derive(Template)]
#[template(path = "produit/liste.html")]
struct ListPage {
    frame: Frame,
    list: List,
    form: FormState,
    choices: Choices,
    items: Vec<Produit>,
    page: u64,
    pages: u64,
    span: Span,
    can_create: bool,
}

/// Un élément, avec tous ses champs.
#[derive(Template)]
#[template(path = "produit/fiche.html")]
struct SheetPage {
    frame: Frame,
    item: Produit,
    basket: Basket,
    can_update: bool,
    can_delete: bool,
}

/// Sert à la création, sans identifiant, et à la modification.
#[derive(Template)]
#[template(path = "produit/formulaire.html")]
struct FormPage {
    frame: Frame,
    form: FormState,
    choices: Choices,
    id: Option<i64>,
}

/// Éléments proposés pour chaque lien.
struct Choices {
    categorie_id: Vec<Choice>,
    etiquettes_ids: Vec<Choice>,
}

impl Choices {
    /// L'élément déjà choisi est toujours proposé : enregistrer ne change pas un lien sans le dire.
    async fn read(service: &ProduitService, form: &FormState) -> Result<Self> {
        Ok(Self {
            categorie_id: service
                .categorie_choices(form.ids("categorie_id").into_iter().next())
                .await?,
            etiquettes_ids: service
                .etiquettes_choices(form.ids("etiquettes_ids"))
                .await?,
        })
    }
}

impl FormPage {
    fn new(frame: Frame, form: FormState, choices: Choices, id: Option<i64>) -> Self {
        Self {
            frame,
            form,
            choices,
            id,
        }
    }
}

#[derive(Template)]
#[template(path = "produit/suppression.html")]
struct DeletePage {
    frame: Frame,
    item: Produit,
}

#[derive(Template)]
#[template(path = "produit/fichier.html")]
struct FilePage {
    frame: Frame,
    title: String,
    /// Nom du fichier, vide s'il n'y en a pas.
    name: String,
    is_image: bool,
    /// Adresse du contenu.
    content: String,
    action: String,
    can_update: bool,
}

impl FilePage {
    fn new(
        frame: Frame,
        id: i64,
        field: &str,
        label: &str,
        file: Option<imbolo_runtime::file::FileInfo>,
    ) -> Self {
        Self {
            title: format!("{} : {}", frame.t("Produit"), frame.t(label)),
            is_image: file
                .as_ref()
                .is_some_and(imbolo_runtime::file::FileInfo::is_image),
            name: file.map(|file| file.name).unwrap_or_default(),
            content: format!("/api/v1/catalogue/produits/{id}/fichiers/{field}"),
            action: format!("{LIST}/{id}/{field}"),
            can_update: frame.allows(UPDATE),
            frame,
        }
    }
}

pub fn routes(service: Arc<ProduitService>) -> Routes {
    Routes::new()
        .page("/", READ, list)
        .action("/", CREATE, create)
        .page("/ajout", CREATE, create_page)
        .page("/{id}", UPDATE, update_page)
        .action("/{id}", UPDATE, update)
        .page("/{id}/fiche", READ, sheet)
        .page("/{id}/suppression", DELETE, delete_page)
        .action("/{id}/suppression", DELETE, delete)
        .page("/{id}/photo", READ, photo_page)
        .file_form("/{id}/photo", UPDATE, |service: &Arc<ProduitService>| {
            service.photo()
        })
        .with_state(service)
}

async fn list(
    State(service): Service,
    frame: Frame,
    Criteria {
        state: form,
        content,
    }: Criteria<ProduitQuery>,
) -> Result<Page<ListPage>> {
    let query = content?;
    let page = query.page;
    let search = query.criteria()?;
    let items = service.list(&search, page, PAGE_SIZE).await?;
    let total = service.count(&search).await?;
    let pages = total.div_ceil(PAGE_SIZE);
    let can_create = frame.allows(CREATE);
    let choices = Choices::read(&service, &form).await?;
    let list = List::new(LIST, FILTERS, form.clone());
    let span = Span::new(&list, page, PAGE_SIZE, items.len() as u64, Some(total));
    Ok(Page(ListPage {
        list,
        frame,
        form,
        choices,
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
    Query(wish): Query<Wish>,
) -> Result<Page<SheetPage>> {
    let item = service.find(id).await?;
    Ok(Page(SheetPage {
        basket: Basket::new(&item.content, wish.quantity()),
        can_update: frame.allows(UPDATE),
        can_delete: frame.allows(DELETE),
        frame,
        item,
    }))
}

async fn create_page(State(service): Service, frame: Frame) -> Result<Page<FormPage>> {
    let form = FormState::filled([("etat", "en_vente")]);
    let choices = Choices::read(&service, &form).await?;
    Ok(Page(FormPage::new(frame, form, choices, None)))
}

async fn create(
    State(service): Service,
    frame: Frame,
    Form { state, content }: Form<ProduitRequest>,
) -> Result<Response> {
    let saved = match content {
        Ok(request) => service.create(request.into()).await,
        Err(error) => Err(error),
    };
    match saved {
        Ok(_) => Ok(done(LIST, "cree")?.into_response()),
        Err(error) => {
            let choices = Choices::read(&service, &state).await?;
            again(state, error, |form| {
                FormPage::new(frame, form, choices, None)
            })
        }
    }
}

async fn update_page(
    State(service): Service,
    frame: Frame,
    Path(id): Path<i64>,
) -> Result<Page<FormPage>> {
    let form = fill(service.find(id).await?.content);
    let choices = Choices::read(&service, &form).await?;
    Ok(Page(FormPage::new(frame, form, choices, Some(id))))
}

async fn update(
    State(service): Service,
    frame: Frame,
    Path(id): Path<i64>,
    Form { state, content }: Form<ProduitRequest>,
) -> Result<Response> {
    let saved = match content {
        Ok(request) => service.update(id, request.into()).await,
        Err(error) => Err(error),
    };
    match saved {
        Ok(_) => Ok(done(LIST, "modifie")?.into_response()),
        Err(error) => {
            let choices = Choices::read(&service, &state).await?;
            again(state, error, |form| {
                FormPage::new(frame, form, choices, Some(id))
            })
        }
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

async fn photo_page(
    State(service): Service,
    frame: Frame,
    Path(id): Path<i64>,
) -> Result<Page<FilePage>> {
    let file = service.find(id).await?.photo;
    Ok(Page(FilePage::new(frame, id, "photo", "Photo", file)))
}
/// Valeurs enregistrées, telles que le formulaire les affiche.
fn fill(content: ProduitContent) -> FormState {
    FormState::filled([
        ("nom", content.nom),
        ("reference", content.reference),
        ("description", content.description.unwrap_or_default()),
        ("prix", content.prix.to_string()),
        ("stock", content.stock.to_string()),
        ("etat", content.etat),
        ("matiere", content.matiere.unwrap_or_default()),
        ("couleur", content.couleur.unwrap_or_default()),
        (
            "parution",
            content
                .parution
                .map(|value| value.to_string())
                .unwrap_or_default(),
        ),
        ("fabricant", content.fabricant.unwrap_or_default()),
        ("categorie_id", content.categorie_id.to_string()),
        (
            "etiquettes_ids",
            content
                .etiquettes_ids
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join(","),
        ),
    ])
}
