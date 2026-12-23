//! Ajout des comptes à un projet.

use std::path::{Path, PathBuf};

use fw_manifest::{Database, InterfaceKind, Manifest};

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

macro_rules! page {
    ($name:literal) => {
        (
            concat!("modules/auth/templates/", $name, ".html"),
            include_str!(concat!(
                "../templates/auth/pages/templates/",
                $name,
                ".html"
            )),
        )
    };
}

/// Dossiers où un module trouve ses gabarits et ceux de tout le projet.
pub(crate) const ASKAMA: &str = include_str!("../templates/auth/pages/askama.toml");

/// Pages, ajoutées si le projet a des écrans rendus par le serveur.
const PAGES: [(&str, &str); 13] = [
    ("modules/auth/askama.toml", ASKAMA),
    (
        "modules/auth/src/pages.rs",
        include_str!("../templates/auth/pages/pages.rs.txt"),
    ),
    (
        "modules/auth/src/pages/security.rs",
        include_str!("../templates/auth/pages/security.rs.txt"),
    ),
    (
        "app/tests/auth_pages.rs",
        include_str!("../templates/auth/pages/test.rs.txt"),
    ),
    page!("connexion"),
    page!("inscription"),
    page!("compte"),
    page!("liaison"),
    page!("mot_de_passe"),
    page!("double_authentification"),
    page!("double_authentification_activation"),
    page!("double_authentification_retrait"),
    page!("codes_de_secours"),
];

/// Lignes propres aux pages, dans les fichiers communs.
const PAGE_LINES: [(&str, &str); 5] = [
    ("{{module}}", "mod pages;\n\n"),
    ("{{routes}}", ".merge(pages::routes(Arc::clone(&accounts)))"),
    ("{{askama}}", "askama.workspace = true\n"),
    ("{{axum}}", "axum.workspace = true\n"),
    ("{{serde}}", "serde.workspace = true\n"),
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
    let has_pages = manifest.has_interface(InterfaceKind::Server);
    let fill = |content: &str| {
        PAGE_LINES
            .iter()
            .fold(content.to_owned(), |text, (from, to)| {
                text.replace(from, if has_pages { to } else { "" })
            })
    };
    let pages = PAGES.iter().filter(|_| has_pages);
    for (path, content) in FILES.iter().chain(pages) {
        workspace.create(Path::new(path), &fill(content))?;
    }
    workspace.add_dependency("auth", "modules/auth")?;
    workspace.add_dependency("auth-contract", "contracts/auth")?;
    for package in ["fw-auth", "fw-data"] {
        workspace.add_framework_dependency(package)?;
    }
    workspace.save_manifest(manifest)
}
