//! Colonne d'un nombre à virgule, enregistré en unités entières.
//!
//! Un entier garde le nombre exact et l'ordre sur toutes les bases. SQLite n'a pas de type
//! décimal : il arrondirait. 12,50 est donc enregistré `1250`.

use imbolo_runtime::decimal::Decimal;

use crate::column::column;

/// Colonne d'un nombre avec `SCALE` chiffres après la virgule.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DecimalColumn<const SCALE: u32>(Decimal<SCALE>);

impl<const SCALE: u32> From<DecimalColumn<SCALE>> for i64 {
    fn from(DecimalColumn(number): DecimalColumn<SCALE>) -> Self {
        number.units()
    }
}

impl<const SCALE: u32> From<i64> for DecimalColumn<SCALE> {
    fn from(units: i64) -> Self {
        Self(Decimal::from_units(units))
    }
}

column!(DecimalColumn<SCALE>, Decimal<SCALE>, i64, SCALE);
