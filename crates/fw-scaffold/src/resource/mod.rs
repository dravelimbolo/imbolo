//! Ajout d'une ressource complète à un module.
//!
//! Les fichiers créés appartiennent au développeur : ils ne sont jamais réécrits.

mod field;
mod render;
mod workspace;

use std::path::PathBuf;

use fw_manifest::{Database, Manifest};

pub use field::{Field, FieldType};

use crate::ScaffoldError;
use workspace::Workspace;

/// Ressource à créer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resource {
    /// Nom au singulier, par exemple `Produit`.
    pub name: String,
    /// Nom employé dans les URL et la table.
    pub plural: String,
    /// Module qui la reçoit, créé s'il n'existe pas.
    pub module: String,
    /// Base d'un nouveau module.
    pub database: Database,
    /// Champs, sans l'identifiant.
    pub fields: Vec<Field>,
}

impl Resource {
    /// Nom des fichiers : `LigneCommande` devient `ligne_commande`.
    #[must_use]
    pub fn snake_name(&self) -> String {
        snake(&self.name)
    }

    fn validate(&self) -> Result<(), ScaffoldError> {
        let refuse = |message: String| Err(ScaffoldError::InvalidResource(message));
        let letters = self.name.chars().all(|c| c.is_ascii_alphanumeric());
        let snake_name = self.snake_name();
        if !self.name.starts_with(|c: char| c.is_ascii_uppercase()) || !letters {
            return refuse(format!(
                "« {} » : écrire le nom comme Produit ou LigneCommande",
                self.name
            ));
        }
        for name in [&snake_name, &self.plural, &self.module] {
            if !is_identifier(name) || matches!(name.as_str(), "mod" | "wiring" | "migrate" | "app")
            {
                return refuse(format!("nom « {name} » invalide ou réservé"));
            }
        }
        if self.fields.is_empty() {
            return refuse("indiquer au moins un champ, par exemple nom:text".to_owned());
        }
        for (index, field) in self.fields.iter().enumerate() {
            if self.fields[..index]
                .iter()
                .any(|other| other.name == field.name)
            {
                return refuse(format!("le champ « {} » est répété", field.name));
            }
        }
        Ok(())
    }
}

/// Convertit un nom composé en minuscules séparées par `_`.
#[must_use]
pub fn snake(name: &str) -> String {
    let mut text = String::new();
    for (index, letter) in name.char_indices() {
        if letter.is_ascii_uppercase() && index > 0 {
            text.push('_');
        }
        text.push(letter.to_ascii_lowercase());
    }
    text
}

/// Vérifie qu'un nom peut servir dans Rust, une URL et une table.
fn is_identifier(name: &str) -> bool {
    let allowed = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_';
    name.starts_with(|c: char| c.is_ascii_lowercase())
        && name.len() <= 40
        && name.chars().all(allowed)
        && syn::parse_str::<syn::Ident>(name).is_ok()
}

/// Crée la ressource et met le câblage à jour. Rend les fichiers écrits ou complétés.
///
/// # Errors
///
/// En cas d'échec, le projet retrouve son état initial.
pub fn add(
    root: &std::path::Path,
    manifest: &Manifest,
    resource: &Resource,
    date: &str,
) -> Result<Vec<PathBuf>, ScaffoldError> {
    resource.validate()?;
    let mut workspace = Workspace::new(root);
    let outcome = workspace::write_resource(&mut workspace, manifest, resource, date);
    if outcome.is_err() {
        workspace.restore();
        outcome?;
    }
    Ok(workspace.files())
}
