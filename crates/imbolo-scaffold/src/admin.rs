//! Ajout de l'espace d'administration à un projet.

use std::path::{Path, PathBuf};

use imbolo_manifest::{InterfaceKind, Manifest};

use crate::ScaffoldError;
use crate::workspace::reversible;

const CRATE: &str = "imbolo-admin";
const SETTINGS: &str = "interface/src/administration.rs";
const TEST: &str = "app/tests/administration.rs";
const CARGO: &str = "interface/Cargo.toml";
const RUNTIME: &str = "imbolo-runtime.workspace = true\n";

/// Ajoute l'espace. Rend les fichiers écrits ou complétés.
///
/// # Errors
///
/// En cas d'échec, le projet retrouve son état initial.
pub fn add(root: &Path, manifest: &Manifest) -> Result<Vec<PathBuf>, ScaffoldError> {
    if !manifest.has_interface(InterfaceKind::Server) {
        return Err(ScaffoldError::MissingPages);
    }
    if !manifest
        .modules()
        .contains_key(imbolo_codegen::IDENTITY_MODULE)
    {
        return Err(ScaffoldError::MissingAdministrator);
    }
    reversible(root, |workspace| {
        workspace.create(Path::new(SETTINGS), &settings(root, manifest)?)?;
        workspace.create(
            Path::new(TEST),
            include_str!("../templates/admin/test.rs.txt"),
        )?;
        workspace.add_framework_dependency(CRATE)?;
        let line = format!("{CRATE}.workspace = true\n{RUNTIME}");
        workspace.replace(Path::new(CARGO), RUNTIME, &line)?;
        workspace.declare(Path::new("interface/src/lib.rs"), "administration", "")?;
        workspace.save_manifest(manifest)
    })
}

/// Réglages préremplis : il ne reste qu'à choisir une icône pour chaque ressource.
fn settings(root: &Path, manifest: &Manifest) -> Result<String, ScaffoldError> {
    let names = imbolo_codegen::administration::names(root, manifest)?;
    let lines = names
        .iter()
        .map(|name| format!(".resource({name:?}, |resource| resource.icon(Icon::List))"));
    let imports = if names.is_empty() {
        "Settings"
    } else {
        "{Icon, Settings}"
    };
    let text = include_str!("../templates/admin/administration.rs.txt");
    let text = text.replace("{{imports}}", imports);
    let text = text.replace("{{resources}}", &lines.collect::<String>());
    Ok(imbolo_codegen::format_rust(root, &text)?)
}
