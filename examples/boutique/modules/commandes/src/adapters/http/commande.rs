//! Lecture des commandes, réservée aux personnes autorisées.
//!
//! Une commande se passe seulement par `purchase` : une écriture directe ne réserverait aucun stock.

use std::sync::Arc;

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use imbolo_runtime::Result;
use imbolo_runtime::access::{Access, Routes};
use imbolo_runtime::input::{Criteria, Order, Path};
use imbolo_runtime::page::Total;
use imbolo_runtime::utoipa::{self, IntoParams, ToSchema};
use serde::{Deserialize, Serialize};

use crate::application::commande::{CommandeService, MAXIMUM_PAGE_SIZE};
use crate::domain::commande::{Commande, CommandeSearch, CommandeSort};

/// Chemin des URL dans le module.
pub const PATH: &str = "/commandes";

/// Règle des lectures.
pub(super) const READ: Access = Access::Permission("commandes.commandes.voir");
type Service = State<Arc<CommandeService>>;

#[derive(Serialize, ToSchema)]
pub(super) struct CommandeResponse {
    id: i64,
    /// Champ : text,max=40,unique.
    #[schema(max_length = 40)]
    /// Libellé : Référence.
    reference: String,
    /// Champ : int,min=1.
    #[schema(minimum = 1)]
    /// Libellé : Numéro du produit.
    produit: i64,
    /// Champ : text,max=80.
    #[schema(max_length = 80)]
    article: String,
    /// Champ : int,min=1.
    #[schema(minimum = 1)]
    /// Libellé : Quantité.
    quantite: i64,
    /// Champ : decimal,min=0.
    #[schema(value_type = String, pattern = "^-?[0-9]+([.][0-9]{1,2})?$", examples("42.50"))]
    total: imbolo_runtime::decimal::Decimal<2>,
    #[schema(value_type = String, format = DateTime, examples("2026-07-14T07:30:00Z"))]
    /// Libellé : Passée le.
    passee_le: imbolo_runtime::time::Instant,
}

/// Page demandée et critères d'une liste.
#[derive(Deserialize, IntoParams)]
pub(super) struct CommandeQuery {
    /// Numéro de la page. La première porte le numéro 0.
    #[serde(default)]
    pub(super) page: u64,
    /// Nombre d'éléments par page.
    #[serde(default = "default_size")]
    size: u64,
    /// Texte cherché dans `reference`, `article`, sans tenir compte des majuscules.
    #[serde(default)]
    search: String,
    /// Ordre : `id`, `reference`, `produit`, `article`, `quantite`, `total`, `passee_le`. Un `-` placé devant l'inverse.
    #[serde(default)]
    sort: String,
}

impl CommandeQuery {
    /// Critères donnés au service.
    pub(super) fn criteria(self) -> Result<CommandeSearch> {
        Ok(CommandeSearch {
            search: self.search,
            sort: Order::read(&self.sort, &CommandeSort::ALL)?,
        })
    }
}

fn default_size() -> u64 {
    MAXIMUM_PAGE_SIZE
}

impl From<Commande> for CommandeResponse {
    fn from(Commande { id, content }: Commande) -> Self {
        Self {
            id,
            reference: content.reference,
            produit: content.produit,
            article: content.article,
            quantite: content.quantite,
            total: content.total,
            passee_le: content.passee_le,
        }
    }
}

pub fn routes(service: Arc<CommandeService>) -> Routes {
    Routes::new()
        .get("/", READ, list)
        .summary("Commandes : lister")
        .parameters::<CommandeQuery>()
        .returns_list::<CommandeResponse>(StatusCode::OK)
        .counted()
        .get("/{id}", READ, find)
        .summary("Commande : lire")
        .returns::<CommandeResponse>(StatusCode::OK)
        .with_state(service)
}

async fn list(
    State(service): Service,
    Criteria { content, .. }: Criteria<CommandeQuery>,
) -> Result<(Total, Json<Vec<CommandeResponse>>)> {
    let query = content?;
    let (page, size) = (query.page, query.size);
    let search = query.criteria()?;
    let total = Total(service.count(&search).await?);
    let items = service.list(&search, page, size).await?;
    Ok((total, Json(items.into_iter().map(Into::into).collect())))
}

async fn find(State(service): Service, Path(id): Path<i64>) -> Result<Json<CommandeResponse>> {
    Ok(Json(service.find(id).await?.into()))
}
