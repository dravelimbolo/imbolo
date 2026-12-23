//! Ajout de l'envoi de messages à un projet.

use std::path::{Path, PathBuf};

use fw_manifest::Manifest;

use crate::ScaffoldError;
use crate::workspace::reversible;

pub(crate) const CRATE: &str = "fw-mail";
const MODULE: &str = "modules/auth/src/lib.rs";
const PACKAGE: &str = "modules/auth/Cargo.toml";

/// Lignes du module `auth` à compléter, telles que `fw add auth` les écrit.
const EDITS: [(&str, &str, &str); 4] = [
    (
        MODULE,
        "database: DatabaseConnection)",
        "database: DatabaseConnection, mailer: Mailer)",
    ),
    (
        MODULE,
        "Accounts::new(database, settings())",
        "Accounts::new(database, settings()).with_mailer(mailer)",
    ),
    (
        MODULE,
        "use fw_runtime::Result;\n",
        "use fw_mail::Mailer;\nuse fw_runtime::Result;\n",
    ),
    (
        PACKAGE,
        "fw-data.workspace = true\n",
        "fw-data.workspace = true\nfw-mail.workspace = true\n",
    ),
];

/// Ajoute l'envoi de messages, et l'utilise dans le module `auth` s'il existe.
///
/// # Errors
///
/// En cas d'échec, le projet retrouve son état initial. Un module `auth` trop différent de
/// celui fourni est laissé intact, et l'erreur indique la ligne à écrire.
pub fn add(root: &Path, manifest: &Manifest) -> Result<Vec<PathBuf>, ScaffoldError> {
    reversible(root, |workspace| {
        workspace.add_framework_dependency(CRATE)?;
        let has_accounts = manifest.modules().contains_key(fw_codegen::IDENTITY_MODULE);
        if has_accounts && !workspace.read(Path::new(MODULE))?.contains("Mailer") {
            for (path, from, to) in EDITS {
                workspace.replace(Path::new(path), from, to)?;
            }
        }
        workspace.save_manifest(manifest)
    })
}
