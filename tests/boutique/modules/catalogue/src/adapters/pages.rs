//! Pages du catalogue : la liste et la fiche d'un produit.

use std::sync::Arc;

use askama::Template;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use catalogue_contract::{Catalogue, Product};
use imbolo_runtime::access::{Access, Routes};
use imbolo_runtime::page::Page;
use imbolo_runtime::{ErrorKind, Result};
use serde::Deserialize;
use uuid::Uuid;

use crate::application::CatalogueService;

type Service = State<Arc<CatalogueService>>;

/// Au-delà, un champ numérique remplace les quantités affichées une à une.
const SHOWN_QUANTITIES: u32 = 10;

#[derive(Template)]
#[template(path = "catalogue.html")]
struct ListPage {
    products: Vec<Product>,
}

#[derive(Template)]
#[template(path = "produit.html")]
struct ProductPage {
    product: Product,
    choices: Vec<Choice>,
    quantity: u32,
    total_cents: u64,
    /// Rend l'envoi répété d'un même formulaire sans effet.
    request: Uuid,
}

#[derive(Template)]
#[template(path = "introuvable.html")]
struct MissingPage;

/// Quantité proposée et son total. Le serveur le recalcule à la commande.
struct Choice {
    quantity: u32,
    total_cents: u64,
}

#[derive(Deserialize)]
struct Wish {
    quantite: Option<String>,
}

pub fn routes(service: Arc<CatalogueService>) -> Routes {
    Routes::new()
        .page("/pages/produits", Access::Public, list)
        .page("/pages/produits/{id}", Access::Public, show)
        .with_state(service)
}

async fn list(State(service): Service) -> Result<Page<ListPage>> {
    let products = service.list().await?;
    Ok(Page(ListPage { products }))
}

async fn show(
    State(service): Service,
    Path(id): Path<u64>,
    Query(wish): Query<Wish>,
) -> Result<Response> {
    let product = match service.find(id).await {
        Err(error) if error.kind == ErrorKind::NotFound => {
            return Ok((StatusCode::NOT_FOUND, Page(MissingPage)).into_response());
        }
        found => found?,
    };
    let wished = wish.quantite.and_then(|text| text.parse().ok());
    Ok(Page(ProductPage::new(product, wished.unwrap_or(1))).into_response())
}

impl ProductPage {
    fn new(product: Product, wished: u32) -> Self {
        let total = |quantity: u32| product.price_cents.saturating_mul(u64::from(quantity));
        let choice = |quantity| Choice {
            quantity,
            total_cents: total(quantity),
        };
        let shown = if product.stock <= SHOWN_QUANTITIES {
            product.stock
        } else {
            0
        };
        // Un stock vide garde 1 : la page n'affiche alors aucun formulaire.
        let quantity = wished.clamp(1, product.stock.max(1));
        Self {
            choices: (1..=shown).map(choice).collect(),
            quantity,
            total_cents: total(quantity),
            request: Uuid::new_v4(),
            product,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(stock: u32, wished: u32) -> ProductPage {
        let product = Product {
            id: 1,
            name: "Chaise".to_owned(),
            price_cents: 8_900,
            stock,
        };
        ProductPage::new(product, wished)
    }

    #[test]
    fn borne_la_quantite_demandee_par_le_stock() {
        let few = page(4, 9);
        assert_eq!((few.quantity, few.total_cents), (4, 35_600));
        assert_eq!(few.choices.len(), 4);
        assert_eq!(page(4, 0).quantity, 1);
        let many = page(50, 12);
        assert!(many.choices.is_empty());
        assert_eq!((many.quantity, many.total_cents), (12, 106_800));
        assert!(page(0, 1).render().unwrap().contains("Épuisé"));
    }
}
