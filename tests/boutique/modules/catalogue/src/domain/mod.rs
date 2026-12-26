//! Règles du stock.

use std::collections::BTreeMap;

/// Refus d'une règle métier.
#[derive(Debug, PartialEq, Eq)]
pub enum StockError {
    ZeroQuantity,
    Insufficient { available: u32 },
    ReservationReleased,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Reservation {
    Active(u32),
    Released,
}

/// Produit et ses réservations.
#[derive(Debug, Clone)]
pub struct StockedProduct {
    pub id: u64,
    pub name: String,
    pub price_cents: u64,
    pub stock: u32,
    reservations: BTreeMap<String, Reservation>,
}

impl StockedProduct {
    pub fn new(id: u64, name: String, price_cents: u64, stock: u32) -> Self {
        Self {
            id,
            name,
            price_cents,
            stock,
            reservations: BTreeMap::new(),
        }
    }

    pub fn reserve(&mut self, key: &str, quantity: u32) -> Result<(), StockError> {
        match self.reservations.get(key) {
            Some(Reservation::Active(_)) => return Ok(()),
            Some(Reservation::Released) => return Err(StockError::ReservationReleased),
            None if quantity == 0 => return Err(StockError::ZeroQuantity),
            None => {}
        }
        let available = self.stock;
        self.stock = available
            .checked_sub(quantity)
            .ok_or(StockError::Insufficient { available })?;
        self.reservations
            .insert(key.to_owned(), Reservation::Active(quantity));
        Ok(())
    }

    /// Rend le stock une seule fois, même si l'annulation est répétée.
    pub fn release(&mut self, key: &str) {
        if let Some(Reservation::Active(quantity)) = self.reservations.get(key).copied() {
            self.stock += quantity;
            self.reservations
                .insert(key.to_owned(), Reservation::Released);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn product() -> StockedProduct {
        StockedProduct::new(1, "Lampe".to_owned(), 1_500, 5)
    }

    #[test]
    fn une_cle_ne_reserve_qu_une_fois() {
        let mut product = product();
        assert_eq!(product.reserve("a", 2), Ok(()));
        assert_eq!(product.reserve("a", 2), Ok(()));
        assert_eq!(product.stock, 3);
    }

    #[test]
    fn une_annulation_repetee_rend_le_stock_une_fois() {
        let mut product = product();
        product.reserve("a", 2).unwrap();
        product.release("a");
        product.release("a");
        assert_eq!(product.stock, 5);
        assert_eq!(
            product.reserve("a", 2),
            Err(StockError::ReservationReleased)
        );
    }

    #[test]
    fn refuse_un_stock_insuffisant_ou_une_quantite_nulle() {
        let mut product = product();
        assert_eq!(
            product.reserve("a", 6),
            Err(StockError::Insufficient { available: 5 })
        );
        assert_eq!(product.reserve("a", 0), Err(StockError::ZeroQuantity));
        assert_eq!(product.stock, 5);
    }
}
