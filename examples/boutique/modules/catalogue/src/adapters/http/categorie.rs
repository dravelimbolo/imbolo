//! URL publiques de Categorie.

use std::sync::Arc;

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use imbolo_runtime::Result;
use imbolo_runtime::access::{Access, Routes};
use imbolo_runtime::input::{Criteria, Input, Order, Path};
use imbolo_runtime::page::Total;
use imbolo_runtime::utoipa::{self, IntoParams, ToSchema};
use serde::{Deserialize, Serialize};

use crate::application::categorie::{CategorieService, MAXIMUM_PAGE_SIZE};
use crate::domain::categorie::{Categorie, CategorieContent, CategorieSearch, CategorieSort};

/// Chemin des URL dans le module.
pub const PATH: &str = "/categories";

/// Règle des lectures : une boutique se visite sans compte.
pub(super) const READ: Access = Access::Public;
/// Règle des créations.
pub(super) const CREATE: Access = Access::Permission("catalogue.categories.ajouter");
/// Règle des modifications.
pub(super) const UPDATE: Access = Access::Permission("catalogue.categories.modifier");
/// Règle des suppressions.
pub(super) const DELETE: Access = Access::Permission("catalogue.categories.supprimer");

type Service = State<Arc<CategorieService>>;

#[derive(Serialize, ToSchema)]
struct CategorieResponse {
    id: i64,
    /// Champ : text,max=60,unique.
    #[schema(max_length = 60)]
    nom: String,
}

/// Libellés : Catégorie | Catégories.
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct CategorieRequest {
    /// Champ : text,max=60,unique.
    #[schema(max_length = 60)]
    nom: String,
}

/// Page demandée et critères d'une liste.
#[derive(Deserialize, IntoParams)]
pub(super) struct CategorieQuery {
    /// Numéro de la page. La première porte le numéro 0.
    #[serde(default)]
    pub(super) page: u64,
    /// Nombre d'éléments par page.
    #[serde(default = "default_size")]
    size: u64,
    /// Texte cherché dans `nom`, sans tenir compte des majuscules.
    #[serde(default)]
    search: String,
    /// Ordre : `id`, `nom`. Un `-` placé devant l'inverse.
    #[serde(default)]
    sort: String,
}

impl CategorieQuery {
    /// Critères donnés au service.
    pub(super) fn criteria(self) -> Result<CategorieSearch> {
        Ok(CategorieSearch {
            search: self.search,
            sort: Order::read(&self.sort, &CategorieSort::ALL)?,
        })
    }
}

fn default_size() -> u64 {
    MAXIMUM_PAGE_SIZE
}

impl From<Categorie> for CategorieResponse {
    fn from(Categorie { id, content }: Categorie) -> Self {
        Self {
            id,
            nom: content.nom,
        }
    }
}

impl From<CategorieRequest> for CategorieContent {
    fn from(request: CategorieRequest) -> Self {
        Self { nom: request.nom }
    }
}

pub fn routes(service: Arc<CategorieService>) -> Routes {
    Routes::new()
        .get("/", READ, list)
        .summary("Catégories : lister")
        .parameters::<CategorieQuery>()
        .returns_list::<CategorieResponse>(StatusCode::OK)
        .counted()
        .post("/", CREATE, create)
        .summary("Catégorie : ajouter")
        .accepts::<CategorieRequest>()
        .returns::<CategorieResponse>(StatusCode::CREATED)
        .get("/{id}", READ, find)
        .summary("Catégorie : lire")
        .returns::<CategorieResponse>(StatusCode::OK)
        .put("/{id}", UPDATE, update)
        .summary("Catégorie : remplacer")
        .description("Un champ absent ou inconnu est refusé.")
        .accepts::<CategorieRequest>()
        .returns::<CategorieResponse>(StatusCode::OK)
        .delete("/{id}", DELETE, delete)
        .summary("Catégorie : supprimer")
        .answers(StatusCode::NO_CONTENT)
        .with_state(service)
}

async fn list(
    State(service): Service,
    Criteria { content, .. }: Criteria<CategorieQuery>,
) -> Result<(Total, Json<Vec<CategorieResponse>>)> {
    let query = content?;
    let (page, size) = (query.page, query.size);
    let search = query.criteria()?;
    let total = Total(service.count(&search).await?);
    let items = service.list(&search, page, size).await?;
    Ok((total, Json(items.into_iter().map(Into::into).collect())))
}

async fn find(State(service): Service, Path(id): Path<i64>) -> Result<Json<CategorieResponse>> {
    Ok(Json(service.find(id).await?.into()))
}

async fn create(
    State(service): Service,
    Input(request): Input<CategorieRequest>,
) -> Result<(StatusCode, Json<CategorieResponse>)> {
    let created = service.create(request.into()).await?;
    Ok((StatusCode::CREATED, Json(created.into())))
}

async fn update(
    State(service): Service,
    Path(id): Path<i64>,
    Input(request): Input<CategorieRequest>,
) -> Result<Json<CategorieResponse>> {
    Ok(Json(service.update(id, request.into()).await?.into()))
}

async fn delete(State(service): Service, Path(id): Path<i64>) -> Result<StatusCode> {
    service.delete(id).await?;
    Ok(StatusCode::NO_CONTENT)
}
