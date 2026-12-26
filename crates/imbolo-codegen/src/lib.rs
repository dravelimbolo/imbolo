//! Suivi des fichiers générés.
//!
//! Un registre retient l'empreinte de chaque fichier écrit par l'outil. Un
//! fichier absent du registre appartient au développeur et n'est jamais écrit.

pub mod administration;
mod certificates;
mod changes;
mod client;
mod contract;
mod deployment;
pub mod description;
mod events;
mod imports;
mod ledger;
mod module;
mod navigation;
mod permissions;
mod project;
mod topology;
mod translations;
mod wiring;

pub use changes::{Action, Changes, Conflict, ConflictReason};
pub use contract::{Contract, Operation, internal_path as internal_contract_path};
pub use deployment::application_name;
pub use ledger::{LEDGER_PATH, Ledger, resolve};
pub use module::repository_emits;
pub use topology::{
    APPLICATION, IDENTITY_MODULE, Process, database_url_variable, internal_url_variable, processes,
    public_url_variable,
};
pub use translations::{Untranslated, untranslated};
pub use wiring::{format_rust, generate};

use std::path::PathBuf;

/// Échec de la génération.
#[derive(Debug, thiserror::Error)]
pub enum CodegenError {
    /// Fichiers que l'outil refuse de remplacer.
    #[error("aucun fichier n'a été écrit :\n{}", list(.0))]
    Conflicts(Vec<Conflict>),
    /// Chemin qui sort du projet.
    #[error("chemin généré interdit : {}", .0.display())]
    UnsafePath(PathBuf),
    /// Code du projet que le générateur ne sait pas relier.
    #[error("{} : {message}", path.display())]
    Unsupported {
        /// Fichier concerné.
        path: PathBuf,
        /// Explication et correction attendue.
        message: String,
    },
    /// Mise en forme impossible.
    #[error("rustfmt : {0}")]
    Format(String),
    /// Registre illisible.
    #[error("{LEDGER_PATH} est invalide : {0}")]
    Ledger(String),
    /// Erreur du système de fichiers.
    #[error("{} : {source}", path.display())]
    Io {
        /// Fichier concerné.
        path: PathBuf,
        /// Cause système.
        source: std::io::Error,
    },
}

fn list(conflicts: &[Conflict]) -> String {
    let lines: Vec<_> = conflicts
        .iter()
        .map(|conflict| format!("  {conflict}"))
        .collect();
    lines.join("\n")
}
