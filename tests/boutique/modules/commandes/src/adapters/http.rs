//! URL publiques des commandes.

use std::sync::Arc;

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use imbolo_runtime::Result;
use imbolo_runtime::access::{Access, Routes};
use serde::Deserialize;

use crate::application::OrderService;
use crate::domain::Order;

type Service = State<Arc<OrderService>>;

#[derive(Deserialize)]
struct NewOrder {
    reference: String,
    product_id: u64,
    quantity: u32,
}

pub fn routes(service: Arc<OrderService>) -> Routes {
    Routes::new()
        .about("Commandes des clients")
        .post("/", Access::Public, place)
        .summary("Passer une commande")
        .description("Le stock est réservé avant l'enregistrement.")
        .get("/{reference}", Access::Public, find)
        .summary("Commande : lire")
        .with_state(service)
}

async fn place(
    State(service): Service,
    Json(body): Json<NewOrder>,
) -> Result<(StatusCode, Json<Order>)> {
    let order = service
        .place(body.reference, body.product_id, body.quantity)
        .await?;
    Ok((StatusCode::CREATED, Json(order)))
}

async fn find(State(service): Service, Path(reference): Path<String>) -> Result<Json<Order>> {
    service.find(&reference).await.map(Json)
}
