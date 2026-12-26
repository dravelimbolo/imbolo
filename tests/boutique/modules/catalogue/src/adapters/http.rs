//! URL publiques du catalogue.

use std::sync::Arc;

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use catalogue_contract::{Catalogue, Product};
use imbolo_runtime::Result;
use imbolo_runtime::access::{Access, Routes};
use serde::Deserialize;

use crate::application::CatalogueService;

type Service = State<Arc<CatalogueService>>;

#[derive(Deserialize)]
struct NewProduct {
    name: String,
    price_cents: u64,
    stock: u32,
}

pub fn routes(service: Arc<CatalogueService>) -> Routes {
    Routes::new()
        .about("Produits vendus par la boutique")
        .get("/produits", Access::Public, list)
        .summary("Produits : lister")
        .post("/produits", Access::Public, create)
        .summary("Produit : ajouter")
        .get("/produits/{id}", Access::Public, find)
        .summary("Produit : lire")
        .with_state(service)
}

async fn list(State(service): Service) -> Result<Json<Vec<Product>>> {
    service.list().await.map(Json)
}

async fn create(
    State(service): Service,
    Json(body): Json<NewProduct>,
) -> Result<(StatusCode, Json<Product>)> {
    let product = service
        .create(body.name, body.price_cents, body.stock)
        .await?;
    Ok((StatusCode::CREATED, Json(product)))
}

async fn find(State(service): Service, Path(id): Path<u64>) -> Result<Json<Product>> {
    service.find(id).await.map(Json)
}
