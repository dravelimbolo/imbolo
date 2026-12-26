//! Choix d'une quantité sur la fiche, avec son total.

use imbolo_runtime::decimal::Decimal;
use serde::Deserialize;
use uuid::Uuid;

use crate::domain::produit::ProduitContent;

/// Au-delà, un champ numérique remplace les quantités affichées une à une.
const SHOWN_QUANTITIES: i64 = 10;

/// Quantité demandée dans l'adresse de la fiche.
#[derive(Deserialize)]
pub struct Wish {
    quantite: Option<String>,
}

impl Wish {
    pub fn quantity(&self) -> i64 {
        let written = self.quantite.as_deref();
        written.and_then(|text| text.parse().ok()).unwrap_or(1)
    }
}

/// Quantité proposée et son total. Le serveur le recalcule à la commande.
pub struct Choice {
    pub quantity: i64,
    pub total: Decimal<2>,
}

/// Formulaire d'achat d'un produit.
pub struct Basket {
    /// Faux si le produit est épuisé ou si sa vente est en pause.
    pub is_open: bool,
    /// Vide si le stock est trop grand pour tout montrer.
    pub choices: Vec<Choice>,
    pub quantity: i64,
    pub total: Decimal<2>,
    /// Rend l'envoi répété d'un même formulaire sans effet.
    pub request: Uuid,
}

impl Basket {
    pub fn new(product: &ProduitContent, wished: i64) -> Self {
        let total = |quantity| {
            let total = product.prix.checked_mul(quantity);
            total.unwrap_or(Decimal::from_units(i64::MAX))
        };
        let shown = if product.stock <= SHOWN_QUANTITIES {
            product.stock
        } else {
            0
        };
        let choice = |quantity| Choice {
            quantity,
            total: total(quantity),
        };
        let quantity = wished.clamp(1, product.stock.max(1));
        Self {
            is_open: product.stock > 0 && product.etat == "en_vente",
            choices: (1..=shown).map(choice).collect(),
            quantity,
            total: total(quantity),
            request: Uuid::new_v4(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn basket(stock: i64, wished: i64) -> Basket {
        let product = ProduitContent {
            nom: "Chaise".to_owned(),
            reference: "chaise".to_owned(),
            description: None,
            prix: Decimal::from_units(8_900),
            stock,
            etat: "en_vente".to_owned(),
            matiere: None,
            couleur: None,
            parution: None,
            fabricant: None,
            categorie_id: 1,
            etiquettes_ids: Vec::new(),
        };
        Basket::new(&product, wished)
    }

    #[test]
    fn borne_la_quantite_demandee_par_le_stock() {
        let few = basket(4, 9);
        assert_eq!((few.quantity, few.total.units()), (4, 35_600));
        assert_eq!(few.choices.len(), 4);
        assert_eq!(basket(4, 0).quantity, 1);
        let many = basket(50, 12);
        assert!(many.choices.is_empty());
        assert_eq!((many.quantity, many.total.units()), (12, 106_800));
        assert!(!basket(0, 1).is_open);
    }
}
