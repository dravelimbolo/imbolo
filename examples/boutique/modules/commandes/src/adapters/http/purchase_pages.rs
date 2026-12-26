//! Pages d'un achat : l'envoi, le reçu et les refus.

use std::sync::Arc;

use askama::Template;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use catalogue_contract::{Catalogue, Product};
use imbolo_runtime::access::{Access, Routes};
use imbolo_runtime::input::{Form, Path};
use imbolo_runtime::page::{Frame, Page, go_to};
use imbolo_runtime::{Error, ErrorKind, Result};
use serde::Deserialize;
use uuid::Uuid;

use crate::application::purchase::{Purchase, PurchaseService};
use crate::domain::commande::Commande;

/// Chemin des pages dans le module.
pub const PATH: &str = "/pages/achats";

#[derive(Clone)]
struct Shop {
    purchases: Arc<PurchaseService>,
    catalogue: Arc<dyn Catalogue>,
}

/// Formulaire de la fiche. Le prix n'y figure pas : le serveur le connaît.
#[derive(Deserialize)]
struct PurchaseForm {
    produit: i64,
    quantite: i64,
    /// Identifiant du formulaire affiché.
    demande: Uuid,
    /// Quantité dont le total était affiché, si la fiche ne les montre pas tous.
    total_pour: Option<i64>,
}

#[derive(Template)]
#[template(path = "achat/recu.html")]
struct ReceiptPage {
    frame: Frame,
    order: Commande,
}

#[derive(Template)]
#[template(path = "achat/refus.html")]
struct RefusalPage {
    frame: Frame,
    product: Product,
    wished: i64,
}

pub fn routes(purchases: Arc<PurchaseService>, catalogue: Arc<dyn Catalogue>) -> Routes {
    Routes::new()
        .action("/", Access::Public, place)
        .page("/{reference}", Access::Public, show)
        .with_state(Shop {
            purchases,
            catalogue,
        })
}

/// Une commande acceptée mène à son reçu : l'actualiser n'en crée pas une autre.
async fn place(
    State(shop): State<Shop>,
    frame: Frame,
    form: Form<PurchaseForm>,
) -> Result<Response> {
    let form = form.content?;
    if form.total_pour.is_some_and(|shown| shown != form.quantite) {
        return form.show_total();
    }
    match shop.place(&form).await {
        Ok(order) => {
            let receipt = go_to(&format!(
                "/commandes/pages/achats/{}",
                order.content.reference
            ))?;
            Ok(receipt.into_response())
        }
        Err(error) => shop.explain(frame, &form, error).await,
    }
}

async fn show(
    State(shop): State<Shop>,
    frame: Frame,
    Path(reference): Path<String>,
) -> Result<Page<ReceiptPage>> {
    let order = shop.purchases.find(&reference).await?;
    Ok(Page(ReceiptPage { frame, order }))
}

impl Shop {
    /// Deux envois du même formulaire donnent la même commande.
    async fn place(&self, form: &PurchaseForm) -> Result<Commande> {
        let first = form.purchase(form.demande);
        let reference = first.reference.clone();
        let error = match self.purchases.place(first).await {
            Ok(order) => return Ok(order),
            Err(error) => error,
        };
        match self.purchases.find(&reference).await {
            Ok(known) if form.is_same(&known) => Ok(known),
            // Formulaire repris avec un autre choix : c'est une nouvelle commande.
            Ok(_) => self.purchases.place(form.purchase(Uuid::new_v4())).await,
            Err(_) => Err(error),
        }
    }

    /// Le stock a pu changer depuis l'affichage de la fiche.
    async fn explain(&self, frame: Frame, form: &PurchaseForm, error: Error) -> Result<Response> {
        if error.kind != ErrorKind::Conflict {
            return Err(error);
        }
        let page = RefusalPage {
            frame,
            product: self.catalogue.find(form.produit).await?,
            wished: form.quantite,
        };
        Ok((StatusCode::CONFLICT, Page(page)).into_response())
    }
}

impl PurchaseForm {
    fn purchase(&self, request: Uuid) -> Purchase {
        Purchase {
            reference: reference(request),
            product_id: self.produit,
            quantity: self.quantite,
        }
    }

    /// Personne ne commande sans avoir vu le total.
    fn show_total(&self) -> Result<Response> {
        let (product, quantity) = (self.produit, self.quantite);
        let sheet = format!("/catalogue/pages/produits/{product}/fiche?quantite={quantity}");
        Ok(go_to(&sheet)?.into_response())
    }

    fn is_same(&self, order: &Commande) -> bool {
        (order.content.produit, order.content.quantite) == (self.produit, self.quantite)
    }
}

/// Référence lisible au téléphone, trop longue pour être devinée.
fn reference(request: Uuid) -> String {
    let digits = request.simple().to_string().to_uppercase();
    format!("BT-{}-{}-{}", &digits[..4], &digits[4..8], &digits[8..12])
}
