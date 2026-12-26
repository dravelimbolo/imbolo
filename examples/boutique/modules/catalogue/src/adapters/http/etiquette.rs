//! URL publiques de Etiquette.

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

use crate::application::etiquette::{EtiquetteService, MAXIMUM_PAGE_SIZE};
use crate::domain::etiquette::{Etiquette, EtiquetteContent, EtiquetteSearch, EtiquetteSort};

/// Chemin des URL dans le module.
pub const PATH: &str = "/etiquettes";

/// Règle des lectures : une boutique se visite sans compte.
pub(super) const READ: Access = Access::Public;
/// Règle des créations.
pub(super) const CREATE: Access = Access::Permission("catalogue.etiquettes.ajouter");
/// Règle des modifications.
pub(super) const UPDATE: Access = Access::Permission("catalogue.etiquettes.modifier");
/// Règle des suppressions.
pub(super) const DELETE: Access = Access::Permission("catalogue.etiquettes.supprimer");

type Service = State<Arc<EtiquetteService>>;

#[derive(Serialize, ToSchema)]
struct EtiquetteResponse {
    id: i64,
    /// Champ : text,max=40,unique.
    #[schema(max_length = 40)]
    nom: String,
}

/// Libellés : Étiquette | Étiquettes.
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct EtiquetteRequest {
    /// Champ : text,max=40,unique.
    #[schema(max_length = 40)]
    nom: String,
}

/// Page demandée et critères d'une liste.
#[derive(Deserialize, IntoParams)]
pub(super) struct EtiquetteQuery {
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

impl EtiquetteQuery {
    /// Critères donnés au service.
    pub(super) fn criteria(self) -> Result<EtiquetteSearch> {
        Ok(EtiquetteSearch {
            search: self.search,
            sort: Order::read(&self.sort, &EtiquetteSort::ALL)?,
        })
    }
}

fn default_size() -> u64 {
    MAXIMUM_PAGE_SIZE
}

impl From<Etiquette> for EtiquetteResponse {
    fn from(Etiquette { id, content }: Etiquette) -> Self {
        Self {
            id,
            nom: content.nom,
        }
    }
}

impl From<EtiquetteRequest> for EtiquetteContent {
    fn from(request: EtiquetteRequest) -> Self {
        Self { nom: request.nom }
    }
}

pub fn routes(service: Arc<EtiquetteService>) -> Routes {
    Routes::new()
        .get("/", READ, list)
        .summary("Étiquettes : lister")
        .parameters::<EtiquetteQuery>()
        .returns_list::<EtiquetteResponse>(StatusCode::OK)
        .counted()
        .post("/", CREATE, create)
        .summary("Étiquette : ajouter")
        .accepts::<EtiquetteRequest>()
        .returns::<EtiquetteResponse>(StatusCode::CREATED)
        .get("/{id}", READ, find)
        .summary("Étiquette : lire")
        .returns::<EtiquetteResponse>(StatusCode::OK)
        .put("/{id}", UPDATE, update)
        .summary("Étiquette : remplacer")
        .description("Un champ absent ou inconnu est refusé.")
        .accepts::<EtiquetteRequest>()
        .returns::<EtiquetteResponse>(StatusCode::OK)
        .delete("/{id}", DELETE, delete)
        .summary("Étiquette : supprimer")
        .answers(StatusCode::NO_CONTENT)
        .with_state(service)
}

async fn list(
    State(service): Service,
    Criteria { content, .. }: Criteria<EtiquetteQuery>,
) -> Result<(Total, Json<Vec<EtiquetteResponse>>)> {
    let query = content?;
    let (page, size) = (query.page, query.size);
    let search = query.criteria()?;
    let total = Total(service.count(&search).await?);
    let items = service.list(&search, page, size).await?;
    Ok((total, Json(items.into_iter().map(Into::into).collect())))
}

async fn find(State(service): Service, Path(id): Path<i64>) -> Result<Json<EtiquetteResponse>> {
    Ok(Json(service.find(id).await?.into()))
}

async fn create(
    State(service): Service,
    Input(request): Input<EtiquetteRequest>,
) -> Result<(StatusCode, Json<EtiquetteResponse>)> {
    let created = service.create(request.into()).await?;
    Ok((StatusCode::CREATED, Json(created.into())))
}

async fn update(
    State(service): Service,
    Path(id): Path<i64>,
    Input(request): Input<EtiquetteRequest>,
) -> Result<Json<EtiquetteResponse>> {
    Ok(Json(service.update(id, request.into()).await?.into()))
}

async fn delete(State(service): Service, Path(id): Path<i64>) -> Result<StatusCode> {
    service.delete(id).await?;
    Ok(StatusCode::NO_CONTENT)
}
