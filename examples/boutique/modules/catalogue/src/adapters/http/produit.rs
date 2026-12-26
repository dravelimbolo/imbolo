//! URL publiques de Produit.

use std::sync::Arc;

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use imbolo_runtime::Result;
use imbolo_runtime::access::{Access, Routes};
use imbolo_runtime::input::{Choice, Criteria, Input, Order, Path, Query};
use imbolo_runtime::page::Total;
use imbolo_runtime::utoipa::{self, IntoParams, ToSchema};
use serde::{Deserialize, Serialize};

use crate::application::produit::{MAXIMUM_PAGE_SIZE, ProduitService};
use crate::domain::produit::{Produit, ProduitContent, ProduitSearch, ProduitSort};

/// Chemin des URL dans le module.
pub const PATH: &str = "/produits";

/// Règle des lectures : une boutique se visite sans compte.
pub(super) const READ: Access = Access::Public;
/// Règle des créations.
pub(super) const CREATE: Access = Access::Permission("catalogue.produits.ajouter");
/// Règle des modifications.
pub(super) const UPDATE: Access = Access::Permission("catalogue.produits.modifier");
/// Règle des suppressions.
pub(super) const DELETE: Access = Access::Permission("catalogue.produits.supprimer");

type Service = State<Arc<ProduitService>>;

#[derive(Serialize, ToSchema)]
struct ProduitResponse {
    id: i64,
    /// Champ : text,max=80.
    #[schema(max_length = 80)]
    nom: String,
    /// Champ : slug,unique.
    #[schema(max_length = 100)]
    /// Libellé : Référence.
    /// Aide : Dans l’adresse du produit.
    reference: String,
    /// Champ : longtext.
    #[schema(max_length = 10_000)]
    description: Option<String>,
    /// Champ : decimal,min=0.
    #[schema(value_type = String, pattern = "^-?[0-9]+([.][0-9]{1,2})?$", examples("42.50"))]
    prix: imbolo_runtime::decimal::Decimal<2>,
    /// Champ : int,min=0.
    #[schema(minimum = 0)]
    stock: i64,
    /// Champ : choice=en_vente/en_pause,default=en_vente.
    #[schema(pattern = "^(en_vente|en_pause)$")]
    /// Libellé : État.
    etat: String,
    /// Champ : text,max=60.
    #[schema(max_length = 60)]
    /// Libellé : Matière.
    matiere: Option<String>,
    /// Champ : color.
    #[schema(max_length = 7)]
    couleur: Option<String>,
    #[schema(value_type = Option<String>, format = Date, examples("2026-07-14"))]
    parution: Option<imbolo_runtime::time::Date>,
    /// Champ : url.
    #[schema(format = "uri", max_length = 500)]
    /// Libellé : Site du fabricant.
    fabricant: Option<String>,
    /// Identifiant de Categorie.
    /// Libellé : Catégorie.
    categorie_id: i64,
    /// Identifiants de Etiquette.
    #[schema(max_items = 500)]
    /// Libellé : Étiquettes.
    etiquettes_ids: Vec<i64>,
    /// Nom de l'élément lié, en lecture seule.
    categorie: Option<String>,
    /// Noms des éléments liés, dans l'ordre des identifiants, en lecture seule.
    etiquettes: Vec<String>,
    /// Fichier joint, en lecture seule. L'envoyer à `/fichiers/photo`.
    photo: Option<imbolo_runtime::file::FileInfo>,
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct ProduitRequest {
    /// Champ : text,max=80.
    #[schema(max_length = 80)]
    nom: String,
    /// Champ : slug,unique.
    #[schema(max_length = 100)]
    /// Libellé : Référence.
    /// Aide : Dans l’adresse du produit.
    reference: String,
    /// Champ : longtext.
    #[schema(max_length = 10_000)]
    description: Option<String>,
    /// Champ : decimal,min=0.
    #[schema(value_type = String, pattern = "^-?[0-9]+([.][0-9]{1,2})?$", examples("42.50"))]
    prix: imbolo_runtime::decimal::Decimal<2>,
    /// Champ : int,min=0.
    #[schema(minimum = 0)]
    stock: i64,
    /// Champ : choice=en_vente/en_pause,default=en_vente.
    #[schema(pattern = "^(en_vente|en_pause)$")]
    /// Libellé : État.
    etat: String,
    /// Champ : text,max=60.
    #[schema(max_length = 60)]
    /// Libellé : Matière.
    matiere: Option<String>,
    /// Champ : color.
    #[schema(max_length = 7)]
    couleur: Option<String>,
    #[schema(value_type = Option<String>, format = Date, examples("2026-07-14"))]
    parution: Option<imbolo_runtime::time::Date>,
    /// Champ : url.
    #[schema(format = "uri", max_length = 500)]
    /// Libellé : Site du fabricant.
    fabricant: Option<String>,
    /// Identifiant de Categorie.
    /// Libellé : Catégorie.
    categorie_id: i64,
    /// Identifiants de Etiquette.
    #[schema(max_items = 500)]
    /// Libellé : Étiquettes.
    etiquettes_ids: Vec<i64>,
}

/// Page demandée et critères d'une liste.
#[derive(Deserialize, IntoParams)]
pub(super) struct ProduitQuery {
    /// Numéro de la page. La première porte le numéro 0.
    #[serde(default)]
    pub(super) page: u64,
    /// Nombre d'éléments par page.
    #[serde(default = "default_size")]
    size: u64,
    /// Texte cherché dans `nom`, `reference`, `description`, `matiere`, `fabricant`, sans tenir compte des majuscules.
    #[serde(default)]
    search: String,
    /// Ordre : `id`, `nom`, `reference`, `prix`, `stock`, `etat`, `matiere`, `couleur`, `parution`, `fabricant`. Un `-` placé devant l'inverse.
    #[serde(default)]
    sort: String,
    /// Garde seulement les éléments qui ont cette valeur.
    etat: Option<String>,
    /// Garde seulement les éléments qui ont cette valeur.
    categorie_id: Option<i64>,
    /// Garde seulement les éléments qui ont cette valeur.
    etiquettes_ids: Option<i64>,
}

impl ProduitQuery {
    /// Critères donnés au service.
    pub(super) fn criteria(self) -> Result<ProduitSearch> {
        Ok(ProduitSearch {
            search: self.search,
            sort: Order::read(&self.sort, &ProduitSort::ALL)?,
            etat: self.etat,
            categorie_id: self.categorie_id,
            etiquettes_ids: self.etiquettes_ids,
        })
    }
}

/// Élément déjà choisi, toujours proposé.
#[derive(Deserialize, IntoParams)]
struct Current {
    current: Option<i64>,
}

fn default_size() -> u64 {
    MAXIMUM_PAGE_SIZE
}

impl From<Produit> for ProduitResponse {
    fn from(
        Produit {
            id,
            content,
            links,
            photo,
        }: Produit,
    ) -> Self {
        Self {
            id,
            nom: content.nom,
            reference: content.reference,
            description: content.description,
            prix: content.prix,
            stock: content.stock,
            etat: content.etat,
            matiere: content.matiere,
            couleur: content.couleur,
            parution: content.parution,
            fabricant: content.fabricant,
            categorie_id: content.categorie_id,
            etiquettes_ids: content.etiquettes_ids,
            categorie: links.categorie,
            etiquettes: links.etiquettes,
            photo,
        }
    }
}

impl From<ProduitRequest> for ProduitContent {
    fn from(request: ProduitRequest) -> Self {
        Self {
            nom: request.nom,
            reference: request.reference,
            description: request.description,
            prix: request.prix,
            stock: request.stock,
            etat: request.etat,
            matiere: request.matiere,
            couleur: request.couleur,
            parution: request.parution,
            fabricant: request.fabricant,
            categorie_id: request.categorie_id,
            etiquettes_ids: request.etiquettes_ids,
        }
    }
}

pub fn routes(service: Arc<ProduitService>) -> Routes {
    Routes::new()
        .get("/", READ, list)
        .summary("Produits : lister")
        .parameters::<ProduitQuery>()
        .returns_list::<ProduitResponse>(StatusCode::OK)
        .counted()
        .post("/", CREATE, create)
        .summary("Produit : ajouter")
        .accepts::<ProduitRequest>()
        .returns::<ProduitResponse>(StatusCode::CREATED)
        .get("/{id}", READ, find)
        .summary("Produit : lire")
        .returns::<ProduitResponse>(StatusCode::OK)
        .put("/{id}", UPDATE, update)
        .summary("Produit : remplacer")
        .description("Un champ absent ou inconnu est refusé.")
        .accepts::<ProduitRequest>()
        .returns::<ProduitResponse>(StatusCode::OK)
        .delete("/{id}", DELETE, delete)
        .summary("Produit : supprimer")
        .answers(StatusCode::NO_CONTENT)
        .get("/choix/categorie_id", READ, categorie_choices)
        .summary("Éléments à proposer pour `categorie_id`")
        .parameters::<Current>()
        .returns_list::<Choice>(StatusCode::OK)
        .get("/choix/etiquettes_ids", READ, etiquettes_choices)
        .summary("Éléments à proposer pour `etiquettes_ids`")
        .parameters::<Current>()
        .returns_list::<Choice>(StatusCode::OK)
        .file(
            "/{id}/fichiers/photo",
            READ,
            UPDATE,
            |service: &Arc<ProduitService>| service.photo(),
        )
        .with_state(service)
}

async fn list(
    State(service): Service,
    Criteria { content, .. }: Criteria<ProduitQuery>,
) -> Result<(Total, Json<Vec<ProduitResponse>>)> {
    let query = content?;
    let (page, size) = (query.page, query.size);
    let search = query.criteria()?;
    let total = Total(service.count(&search).await?);
    let items = service.list(&search, page, size).await?;
    Ok((total, Json(items.into_iter().map(Into::into).collect())))
}

async fn find(State(service): Service, Path(id): Path<i64>) -> Result<Json<ProduitResponse>> {
    Ok(Json(service.find(id).await?.into()))
}

async fn create(
    State(service): Service,
    Input(request): Input<ProduitRequest>,
) -> Result<(StatusCode, Json<ProduitResponse>)> {
    let created = service.create(request.into()).await?;
    Ok((StatusCode::CREATED, Json(created.into())))
}

async fn update(
    State(service): Service,
    Path(id): Path<i64>,
    Input(request): Input<ProduitRequest>,
) -> Result<Json<ProduitResponse>> {
    Ok(Json(service.update(id, request.into()).await?.into()))
}

async fn delete(State(service): Service, Path(id): Path<i64>) -> Result<StatusCode> {
    service.delete(id).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn categorie_choices(
    State(service): Service,
    Query(Current { current }): Query<Current>,
) -> Result<Json<Vec<Choice>>> {
    Ok(Json(service.categorie_choices(current).await?))
}

async fn etiquettes_choices(
    State(service): Service,
    Query(Current { current }): Query<Current>,
) -> Result<Json<Vec<Choice>>> {
    Ok(Json(
        service
            .etiquettes_choices(current.into_iter().collect())
            .await?,
    ))
}
