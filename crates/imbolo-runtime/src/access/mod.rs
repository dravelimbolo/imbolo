//! Droits d'accès : chaque URL porte une règle, et tout est refusé par défaut.

pub mod cookie;
mod guard;
mod routes;

use serde::{Deserialize, Serialize};

pub use guard::Guard;
pub(crate) use guard::admit;
pub use routes::{API_PREFIX, Routes};

/// Rôle qui gère les comptes et possède tous les droits.
pub const ADMINISTRATOR: &str = "admin";

/// Règle d'accès d'une URL.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Access {
    /// Ouverte à tous.
    Public,
    /// Réservée aux personnes connectées.
    Authenticated,
    /// Réservée aux personnes ayant exactement ce rôle.
    Role(&'static str),
    /// Réservée aux personnes ayant ce droit, comme `catalogue.produits.ajouter`.
    ///
    /// Le rôle [`ADMINISTRATOR`] possède tous les droits.
    Permission(&'static str),
    /// Refusée à tous, administrateur compris : l'action n'est pas proposée.
    Nobody,
}

/// Personne connectée, disponible en paramètre d'une fonction HTTP.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct Identity {
    /// Identifiant du compte.
    pub id: i64,
    /// Rôles accordés.
    pub roles: Vec<String>,
    /// Droits reçus de ses groupes ou accordés directement. Un administrateur les a tous.
    #[serde(default)]
    #[schema(required = true)]
    pub permissions: Vec<String>,
}

impl Identity {
    /// Indique si le rôle est accordé.
    #[must_use]
    pub fn has_role(&self, role: &str) -> bool {
        self.roles.iter().any(|granted| granted == role)
    }

    /// Indique si le droit est accordé.
    #[must_use]
    pub fn can(&self, permission: &str) -> bool {
        self.has_role(ADMINISTRATOR) || self.permissions.iter().any(|granted| granted == permission)
    }

    /// Indique si cette personne passe la règle.
    #[must_use]
    pub fn passes(&self, access: Access) -> bool {
        match access {
            Access::Public | Access::Authenticated => true,
            Access::Role(role) => self.has_role(role),
            Access::Permission(permission) => self.can(permission),
            Access::Nobody => false,
        }
    }
}

#[cfg(test)]
mod tests;
