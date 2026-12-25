//! Nombres à virgule exacts : un prix, un poids, un taux.
//!
//! Un nombre à virgule flottante ne sait pas écrire 0,10 exactement, et l'écart grandit à
//! chaque calcul. Ici, le nombre est compté en unités entières : 12,50 vaut 1 250 centièmes.
//!
//! ```
//! use imbolo_runtime::decimal::Decimal;
//!
//! let price: Decimal<2> = "12,5".parse()?;
//! assert_eq!(price.to_string(), "12.50");
//! assert_eq!(price.checked_mul(3), Some("37.50".parse()?));
//! assert_eq!(price.units(), 1_250);
//! # Ok::<(), imbolo_runtime::Error>(())
//! ```

use std::fmt::{self, Display, Formatter};
use std::str::FromStr;

use serde::{Deserialize, Serialize};

use crate::{Error, ErrorKind, Result};

/// Explication d'un nombre refusé.
const NUMBER: &str = "écrire un nombre comme 12.50";
const PRECISION: &str = "trop de chiffres après la virgule";

/// Nombre exact avec `SCALE` chiffres après la virgule, de 1 à 6.
///
/// Il voyage en texte dans l'API : `"12.50"`. JavaScript arrondirait un nombre.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(try_from = "String", into = "String")]
pub struct Decimal<const SCALE: u32>(i64);

impl<const SCALE: u32> Decimal<SCALE> {
    /// Unités dans un entier : 100 avec deux chiffres après la virgule.
    pub const ONE: i64 = {
        assert!(
            SCALE >= 1 && SCALE <= 6,
            "de 1 à 6 chiffres après la virgule"
        );
        10_i64.pow(SCALE)
    };

    /// Nombre fait de ces unités : 1 250 centièmes donnent 12,50.
    #[must_use]
    pub const fn from_units(units: i64) -> Self {
        Self(units)
    }

    /// Nombre d'unités, pour les calculs et l'enregistrement.
    #[must_use]
    pub const fn units(self) -> i64 {
        self.0
    }

    /// Somme, ou `None` si elle est trop grande.
    #[must_use]
    pub fn checked_add(self, other: Self) -> Option<Self> {
        self.0.checked_add(other.0).map(Self)
    }

    /// Différence, ou `None` si elle est trop grande.
    #[must_use]
    pub fn checked_sub(self, other: Self) -> Option<Self> {
        self.0.checked_sub(other.0).map(Self)
    }

    /// Produit par une quantité, ou `None` s'il est trop grand.
    #[must_use]
    pub fn checked_mul(self, quantity: i64) -> Option<Self> {
        self.0.checked_mul(quantity).map(Self)
    }

    /// Texte sans zéros inutiles, pour une phrase : `5` ou `0.5`.
    pub(crate) fn short(self) -> String {
        let text = self.to_string();
        text.trim_end_matches('0').trim_end_matches('.').to_owned()
    }
}

/// Nombre entier : `Decimal::from(5)` vaut 5,00.
impl<const SCALE: u32> From<i32> for Decimal<SCALE> {
    fn from(whole: i32) -> Self {
        Self(i64::from(whole) * Self::ONE)
    }
}

impl<const SCALE: u32> FromStr for Decimal<SCALE> {
    type Err = Error;

    /// Accepte le point et la virgule, jamais un arrondi.
    fn from_str(text: &str) -> Result<Self> {
        let refuse = |message: &str| Error::new(ErrorKind::Invalid, message);
        let text = text.trim();
        let (sign, digits) = match text.strip_prefix('-') {
            Some(digits) => (-1, digits),
            None => (1, text),
        };
        let (whole, fraction) = match digits.split_once(['.', ',']) {
            Some((_, "")) => return Err(refuse(NUMBER)),
            Some(parts) => parts,
            None => (digits, ""),
        };
        let are_digits = |text: &str| text.bytes().all(|byte| byte.is_ascii_digit());
        if whole.is_empty() || !are_digits(whole) || !are_digits(fraction) {
            return Err(refuse(NUMBER));
        }
        let scale = SCALE as usize;
        if fraction.len() > scale {
            return Err(refuse(PRECISION));
        }
        // Le signe fait partie de la lecture : le plus petit nombre n'a pas d'opposé.
        let sign = if sign < 0 { "-" } else { "" };
        let units = format!("{sign}{whole}{fraction:0<scale$}").parse();
        units.map(Self).map_err(|_| refuse(NUMBER))
    }
}

impl<const SCALE: u32> Display for Decimal<SCALE> {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        let sign = if self.0 < 0 { "-" } else { "" };
        let (units, one) = (self.0.unsigned_abs(), Self::ONE.unsigned_abs());
        let (whole, fraction) = (units / one, units % one);
        let scale = SCALE as usize;
        formatter.pad(&format!("{sign}{whole}.{fraction:0scale$}"))
    }
}

impl<const SCALE: u32> TryFrom<String> for Decimal<SCALE> {
    type Error = Error;

    fn try_from(text: String) -> Result<Self> {
        text.parse()
    }
}

impl<const SCALE: u32> From<Decimal<SCALE>> for String {
    fn from(number: Decimal<SCALE>) -> Self {
        number.to_string()
    }
}

/// Reconnaît, parmi les erreurs de lecture, celles qu'une personne peut comprendre.
pub(crate) fn explanation(error: &str) -> Option<&'static str> {
    [NUMBER, PRECISION]
        .into_iter()
        .find(|message| error.starts_with(message))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lit_et_ecrit_sans_arrondi() {
        for (text, kept) in [
            ("12.50", "12.50"),
            ("12,5", "12.50"),
            (" 7 ", "7.00"),
            ("-0.05", "-0.05"),
            ("0.10", "0.10"),
            ("92233720368547758.07", "92233720368547758.07"),
            ("-92233720368547758.08", "-92233720368547758.08"),
        ] {
            assert_eq!(text.parse::<Decimal<2>>().unwrap().to_string(), kept);
        }
        assert_eq!("0.1".parse::<Decimal<3>>().unwrap().to_string(), "0.100");
    }

    #[test]
    fn explique_un_refus() {
        for text in [
            "",
            "-",
            ".5",
            "5.",
            "1e3",
            "+5",
            "1 000",
            "1.2.3",
            "--1",
            "92233720368547758.08",
        ] {
            let error = text.parse::<Decimal<2>>().unwrap_err();
            assert_eq!(error.message, NUMBER, "{text}");
        }
        let error = "1.234".parse::<Decimal<2>>().unwrap_err();
        assert_eq!(error.message, PRECISION);
    }

    #[test]
    fn calcule_sans_ecart() {
        let tenth: Decimal<2> = "0.10".parse().unwrap();
        let sum = (0..3).try_fold(Decimal::default(), |sum: Decimal<2>, _| {
            sum.checked_add(tenth)
        });
        assert_eq!(sum, Some("0.30".parse().unwrap()));
        assert_eq!(tenth.checked_sub(1.into()), Some("-0.90".parse().unwrap()));
        assert_eq!(Decimal::<2>::from_units(i64::MAX).checked_mul(2), None);
        assert!(tenth < 1.into());
        assert_eq!(
            (tenth.short(), Decimal::<2>::from(100).short()),
            ("0.1".to_owned(), "100".to_owned())
        );
    }
}
