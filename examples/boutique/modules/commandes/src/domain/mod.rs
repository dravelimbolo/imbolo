//! Règles d'une commande.

use serde::Serialize;

/// Commande acceptée. La référence est choisie par le client et reste unique.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Order {
    pub reference: String,
    pub product_id: u64,
    pub quantity: u32,
    pub total_cents: u64,
}

impl Order {
    /// Renvoie `None` si le total dépasse la capacité de calcul.
    pub fn new(reference: String, product_id: u64, quantity: u32, unit_cents: u64) -> Option<Self> {
        let total_cents = unit_cents.checked_mul(u64::from(quantity))?;
        Some(Self {
            reference,
            product_id,
            quantity,
            total_cents,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calcule_le_total_sans_debordement() {
        let total =
            |quantity, price| Order::new("r".into(), 1, quantity, price).map(|o| o.total_cents);
        assert_eq!(total(3, 1_500), Some(4_500));
        assert_eq!(total(2, u64::MAX), None);
    }
}
