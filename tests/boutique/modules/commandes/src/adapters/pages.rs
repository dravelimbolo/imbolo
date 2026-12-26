//! Pages des commandes : l'envoi, le reçu et les refus.

use std::sync::Arc;

use askama::Template;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use catalogue_contract::{Catalogue, Product};
use imbolo_runtime::access::{Access, Routes};
use imbolo_runtime::input::Form;
use imbolo_runtime::page::{Page, go_to};
use imbolo_runtime::{Error, ErrorKind, Result};
use serde::Deserialize;
use uuid::Uuid;

use crate::application::OrderService;
use crate::domain::Order;

#[derive(Clone)]
struct Shop {
    orders: Arc<OrderService>,
    catalogue: Arc<dyn Catalogue>,
}

/// Formulaire de la fiche. Le prix n'y figure pas : le serveur le connaît.
#[derive(Deserialize)]
struct Purchase {
    produit: u64,
    quantite: u32,
    /// Identifiant du formulaire affiché.
    demande: Uuid,
    /// Quantité dont le total était affiché, si la fiche ne les montre pas tous.
    total_pour: Option<u32>,
}

#[derive(Template)]
#[template(path = "recu.html")]
struct ReceiptPage {
    order: Order,
    /// Absent si le produit a quitté le catalogue.
    product: Option<Product>,
}

#[derive(Template)]
#[template(path = "stock.html")]
struct ShortagePage {
    product: Product,
    wished: u32,
}

pub fn routes(orders: Arc<OrderService>, catalogue: Arc<dyn Catalogue>) -> Routes {
    Routes::new()
        .action("/pages", Access::Public, place)
        .page("/pages/{reference}", Access::Public, show)
        .with_state(Shop { orders, catalogue })
}

/// Une commande acceptée mène à son reçu : l'actualiser n'en crée pas une autre.
async fn place(State(shop): State<Shop>, form: Form<Purchase>) -> Result<Response> {
    let purchase = form.content?;
    if purchase
        .total_pour
        .is_some_and(|shown| shown != purchase.quantite)
    {
        return purchase.show_total();
    }
    match shop.place(&purchase).await {
        Ok(order) => {
            let receipt = go_to(&format!("/commandes/pages/{}", order.reference))?;
            Ok(receipt.into_response())
        }
        Err(error) => shop.explain(&purchase, error).await,
    }
}

async fn show(
    State(shop): State<Shop>,
    Path(reference): Path<String>,
) -> Result<Page<ReceiptPage>> {
    let order = shop.orders.find(&reference).await?;
    let product = shop.catalogue.find(order.product_id).await.ok();
    Ok(Page(ReceiptPage { order, product }))
}

impl Shop {
    /// Deux envois du même formulaire donnent la même commande.
    async fn place(&self, purchase: &Purchase) -> Result<Order> {
        let reference = reference(purchase.demande);
        let orders = &self.orders;
        let placed = orders
            .place(reference.clone(), purchase.produit, purchase.quantite)
            .await;
        let Err(error) = placed else {
            return placed;
        };
        match orders.find(&reference).await {
            Ok(known) if is_same(&known, purchase) => Ok(known),
            // Formulaire repris avec un autre choix : c'est une nouvelle commande.
            Ok(_) => {
                let reference = self::reference(Uuid::new_v4());
                orders
                    .place(reference, purchase.produit, purchase.quantite)
                    .await
            }
            Err(_) => Err(error),
        }
    }

    /// Le stock a pu changer depuis l'affichage de la fiche.
    async fn explain(&self, purchase: &Purchase, error: Error) -> Result<Response> {
        if error.kind != ErrorKind::Conflict {
            return Err(error);
        }
        let product = self.catalogue.find(purchase.produit).await?;
        let page = ShortagePage {
            product,
            wished: purchase.quantite,
        };
        Ok((StatusCode::CONFLICT, Page(page)).into_response())
    }
}

impl Purchase {
    /// Personne ne commande sans avoir vu le total.
    fn show_total(&self) -> Result<Response> {
        let (product, quantity) = (self.produit, self.quantite);
        let sheet = format!("/catalogue/pages/produits/{product}?quantite={quantity}");
        Ok(go_to(&sheet)?.into_response())
    }
}

fn is_same(order: &Order, purchase: &Purchase) -> bool {
    (order.product_id, order.quantity) == (purchase.produit, purchase.quantite)
}

/// Référence courte, lisible au téléphone.
fn reference(request: Uuid) -> String {
    let digits = request.simple().to_string().to_uppercase();
    format!("BT-{}", &digits[..8])
}
