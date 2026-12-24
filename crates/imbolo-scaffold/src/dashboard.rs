//! Ajout du tableau de bord à un projet.

use std::path::{Path, PathBuf};

use imbolo_manifest::{InterfaceKind, Manifest};

use crate::ScaffoldError;
use crate::workspace::reversible;

const FILES: [(&str, &str); 3] = [
    (
        "interface/src/dashboard.rs",
        include_str!("../templates/dashboard/dashboard.rs.txt"),
    ),
    (
        "interface/templates/tableau_de_bord.html",
        include_str!("../templates/dashboard/tableau_de_bord.html"),
    ),
    (
        "app/tests/dashboard.rs",
        include_str!("../templates/dashboard/test.rs.txt"),
    ),
];

/// Ajoute la page. Rend les fichiers écrits ou complétés.
///
/// # Errors
///
/// En cas d'échec, le projet retrouve son état initial.
pub fn add(root: &Path, manifest: &Manifest) -> Result<Vec<PathBuf>, ScaffoldError> {
    if !manifest.has_interface(InterfaceKind::Server) {
        return Err(ScaffoldError::MissingInterface);
    }
    reversible(root, |workspace| {
        for (path, content) in FILES {
            workspace.create(Path::new(path), content)?;
        }
        workspace.declare(Path::new("interface/src/lib.rs"), "dashboard", "")?;
        workspace.save_manifest(manifest)
    })
}
