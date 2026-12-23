//! Suivi des fichiers générés.
//!
//! Un registre retient l'empreinte de chaque fichier écrit par l'outil. Un
//! fichier absent du registre appartient au développeur et n'est jamais écrit.

mod changes;
mod ledger;

pub use changes::{Action, Changes, Conflict, ConflictReason};
pub use ledger::{LEDGER_PATH, Ledger};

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
