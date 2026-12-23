//! Lecture, validation et modification de `fw.toml`.
//!
//! Le document d'origine est conservé : les commentaires et la mise en forme
//! survivent à une modification.

mod error;
mod model;
mod validation;

pub use error::ManifestError;
pub use model::{Architecture, CodeStyle, Database, Deployment, Execution, Module};

use std::collections::BTreeMap;
use std::fmt;

use toml_edit::{DocumentMut, value};

/// Nom du fichier à la racine d'un projet.
pub const FILE_NAME: &str = "fw.toml";
/// Version du format comprise par cet outil.
pub const SCHEMA_VERSION: u32 = 1;

/// Manifeste valide d'un projet.
#[derive(Debug, Clone)]
pub struct Manifest {
    content: model::Content,
    document: DocumentMut,
}

impl Manifest {
    /// Analyse puis valide le texte d'un manifeste.
    ///
    /// # Errors
    ///
    /// Renvoie une erreur si la syntaxe, un champ ou une dépendance est invalide.
    pub fn parse(text: &str) -> Result<Self, ManifestError> {
        let content: model::Content = toml_edit::de::from_str(text)?;
        validation::validate(&content)?;
        let document = text.parse::<DocumentMut>()?;
        Ok(Self { content, document })
    }

    /// Architecture générale du projet.
    #[must_use]
    pub fn architecture(&self) -> &Architecture {
        &self.content.architecture
    }

    /// Modules, triés par nom.
    #[must_use]
    pub fn modules(&self) -> &BTreeMap<String, Module> {
        &self.content.modules
    }

    /// Change le mode d'exécution d'un module sans toucher au reste du fichier.
    ///
    /// # Errors
    ///
    /// Renvoie une erreur si le module n'existe pas.
    pub fn set_execution(&mut self, name: &str, execution: Execution) -> Result<(), ManifestError> {
        let module = self
            .content
            .modules
            .get_mut(name)
            .ok_or_else(|| ManifestError::UnknownModule(name.to_owned()))?;
        module.execution = execution;
        self.document["modules"][name]["execution"] = value(execution.as_str());
        Ok(())
    }
}

impl fmt::Display for Manifest {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.document.fmt(formatter)
    }
}
