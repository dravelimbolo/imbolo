//! Ajout des comptes à un projet.

use std::path::{Path, PathBuf};

use fw_manifest::{Database, Manifest};

use crate::ScaffoldError;
use crate::workspace::{Workspace, reversible};

const FILES: [(&str, &str); 5] = [
    (
        "contracts/auth/Cargo.toml",
        include_str!("../templates/auth/contract.Cargo.toml.txt"),
    ),
    (
        "contracts/auth/src/lib.rs",
        include_str!("../templates/auth/contract.rs.txt"),
    ),
    (
        "modules/auth/Cargo.toml",
        include_str!("../templates/auth/Cargo.toml.txt"),
    ),
    (
        "modules/auth/src/lib.rs",
        include_str!("../templates/auth/lib.rs.txt"),
    ),
    (
        "app/tests/auth.rs",
        include_str!("../templates/auth/test.rs.txt"),
    ),
];

/// Ajoute le module `auth`. Rend les fichiers écrits ou complétés.
///
/// # Errors
///
/// En cas d'échec, le projet retrouve son état initial.
pub fn add(
    root: &Path,
    manifest: &Manifest,
    database: Database,
) -> Result<Vec<PathBuf>, ScaffoldError> {
    let mut manifest = manifest.clone();
    manifest.add_module(fw_codegen::IDENTITY_MODULE, database)?;
    reversible(root, |workspace| write(workspace, &manifest))
}

fn write(workspace: &mut Workspace<'_>, manifest: &Manifest) -> Result<(), ScaffoldError> {
    for (path, content) in FILES {
        workspace.create(Path::new(path), content)?;
    }
    workspace.add_dependency("auth", "modules/auth")?;
    workspace.add_dependency("auth-contract", "contracts/auth")?;
    for package in ["fw-auth", "fw-data"] {
        workspace.add_framework_dependency(package)?;
    }
    workspace.save_manifest(manifest)
}
