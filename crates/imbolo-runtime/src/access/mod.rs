//! Droits d'accès : chaque URL porte une règle, et tout est refusé par défaut.

pub mod cookie;
mod guard;
mod routes;

use serde::{Deserialize, Serialize};

pub use guard::Guard;
pub(crate) use guard::admit;
pub use routes::{API_PREFIX, Routes};

/// Règle d'accès d'une URL.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Access {
    /// Ouverte à tous.
    Public,
    /// Réservée aux personnes connectées.
    Authenticated,
    /// Réservée aux personnes ayant ce rôle.
    Role(&'static str),
}

/// Personne connectée, disponible en paramètre d'une fonction HTTP.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct Identity {
    /// Identifiant du compte.
    pub id: i64,
    /// Rôles accordés.
    pub roles: Vec<String>,
}

impl Identity {
    /// Indique si le rôle est accordé.
    #[must_use]
    pub fn has_role(&self, role: &str) -> bool {
        self.roles.iter().any(|granted| granted == role)
    }
}

#[cfg(test)]
mod tests;
