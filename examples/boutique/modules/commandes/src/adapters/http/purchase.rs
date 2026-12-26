//! Passage d'une commande, ouvert à tous.

use std::sync::Arc;

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use imbolo_runtime::Result;
use imbolo_runtime::access::{Access, Routes};
use imbolo_runtime::input::{Input, Path};
use imbolo_runtime::utoipa::{self, ToSchema};
use serde::Deserialize;

use super::commande::CommandeResponse;
use crate::application::purchase::{Purchase, PurchaseService};

/// Chemin des URL dans le module.
pub const PATH: &str = "/achats";

type Service = State<Arc<PurchaseService>>;

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
struct PurchaseRequest {
    /// Choisie par le client. Elle rend l'envoi répété sans effet.
    #[schema(max_length = 40)]
    reference: String,
    produit: i64,
    #[schema(minimum = 1)]
    quantite: i64,
}

pub fn routes(service: Arc<PurchaseService>) -> Routes {
    Routes::new()
        .post("/", Access::Public, place)
        .summary("Passer une commande")
        .description("Le stock est réservé avant l'enregistrement. Le total vient du catalogue.")
        .accepts::<PurchaseRequest>()
        .returns::<CommandeResponse>(StatusCode::CREATED)
        .get("/{reference}", Access::Public, find)
        .summary("Lire une commande par sa référence")
        .returns::<CommandeResponse>(StatusCode::OK)
        .with_state(service)
}

async fn place(
    State(service): Service,
    Input(request): Input<PurchaseRequest>,
) -> Result<(StatusCode, Json<CommandeResponse>)> {
    let order = service.place(request.into()).await?;
    Ok((StatusCode::CREATED, Json(order.into())))
}

async fn find(
    State(service): Service,
    Path(reference): Path<String>,
) -> Result<Json<CommandeResponse>> {
    Ok(Json(service.find(&reference).await?.into()))
}

impl From<PurchaseRequest> for Purchase {
    fn from(request: PurchaseRequest) -> Self {
        Self {
            reference: request.reference,
            product_id: request.produit,
            quantity: request.quantite,
        }
    }
}
