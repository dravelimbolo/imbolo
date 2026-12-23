//! URL publiques des commandes.

use std::sync::Arc;

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Json, Router};
use fw_runtime::Result;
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

pub fn router(service: Arc<OrderService>) -> Router {
    Router::new()
        .route("/", post(place))
        .route("/{reference}", get(find))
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
