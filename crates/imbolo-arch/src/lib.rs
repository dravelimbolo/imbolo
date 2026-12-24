//! Contrôle des frontières entre couches et entre modules.
//!
//! L'analyse porte sur la syntaxe. Elle ne développe pas les macros : leurs
//! arguments sont examinés, pas le code qu'elles produisent.

mod dependencies;
mod layers;
mod limits;
mod references;
mod rules;
mod sources;
mod transactions;

use std::fmt;
use std::path::{Path, PathBuf};

use imbolo_manifest::Manifest;

pub use transactions::{SharedTransaction, shared_transactions};

/// Règle enfreinte à un endroit précis.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Violation {
    /// Fichier, relatif à la racine du projet.
    pub file: PathBuf,
    /// Ligne, à partir de 1.
    pub line: usize,
    /// Explication et correction attendue.
    pub message: String,
}

impl fmt::Display for Violation {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{}:{} : {}",
            self.file.display(),
            self.line,
            self.message
        )
    }
}

/// Analyse impossible, à distinguer d'une règle enfreinte.
#[derive(Debug, thiserror::Error)]
pub enum AnalysisError {
    /// Fichier ou dossier illisible.
    #[error("{} : lecture impossible : {source}", path.display())]
    Read {
        /// Élément concerné.
        path: PathBuf,
        /// Cause système.
        source: std::io::Error,
    },
    /// Code ou configuration que l'analyse ne comprend pas.
    #[error("{}:{line} : syntaxe invalide : {message}", path.display())]
    Syntax {
        /// Fichier concerné.
        path: PathBuf,
        /// Ligne de l'erreur.
        line: usize,
        /// Détail de l'erreur.
        message: String,
    },
}

/// Contrôle les modules et les contrats d'un projet.
///
/// # Errors
///
/// Renvoie une erreur si un fichier attendu est absent, illisible ou invalide.
pub fn check(root: &Path, manifest: &Manifest) -> Result<Vec<Violation>, AnalysisError> {
    let mut violations = Vec::new();
    for name in manifest.modules().keys() {
        let module = rules::Scope::module(name, manifest);
        violations.extend(dependencies::check(root, &module)?);
        violations.extend(references::check(root, &module)?);
        let contract = rules::Scope::contract(name, manifest);
        if root.join(contract.directory()).is_dir() {
            violations.extend(dependencies::check(root, &contract)?);
            violations.extend(references::check(root, &contract)?);
        }
    }
    violations.extend(transactions::check(root, manifest)?);
    violations.extend(limits::check(root, manifest)?);
    violations.sort();
    violations.dedup();
    Ok(violations)
}
