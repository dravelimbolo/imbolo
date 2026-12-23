//! Jeton partagé par les processus d'une même application.

use std::sync::Arc;
use std::{env, io};

use subtle::ConstantTimeEq;

/// Variable contenant le jeton partagé par les services.
pub const TOKEN_VARIABLE: &str = "FW_INTERNAL_TOKEN";
const MINIMUM_LENGTH: usize = 32;

/// Jeton partagé. Sa valeur n'est jamais affichée.
#[derive(Clone)]
pub struct Token(Arc<str>);

impl Token {
    /// Lit le jeton dans l'environnement.
    ///
    /// # Errors
    ///
    /// Renvoie une erreur si le jeton est absent ou trop court.
    pub fn from_env() -> io::Result<Self> {
        Self::optional()?.ok_or_else(|| {
            io::Error::other(format!("la variable {TOKEN_VARIABLE} est obligatoire"))
        })
    }

    /// Lit le jeton s'il existe. Un jeton trop court reste une erreur.
    pub(crate) fn optional() -> io::Result<Option<Self>> {
        env::var(TOKEN_VARIABLE)
            .ok()
            .map(|value| Self::new(&value))
            .transpose()
    }

    pub(crate) fn new(value: &str) -> io::Result<Self> {
        if value.len() < MINIMUM_LENGTH {
            return Err(io::Error::other(format!(
                "{TOKEN_VARIABLE} doit contenir au moins {MINIMUM_LENGTH} caractères"
            )));
        }
        Ok(Self(value.into()))
    }

    /// Compare en temps constant.
    pub(crate) fn matches(&self, received: &[u8]) -> bool {
        received.ct_eq(self.0.as_bytes()).into()
    }

    #[cfg(feature = "remote")]
    pub(crate) fn expose(&self) -> &str {
        &self.0
    }
}
