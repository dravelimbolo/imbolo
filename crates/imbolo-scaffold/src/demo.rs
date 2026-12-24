//! Exemples d'un module, écrits une fois puis laissés au développeur.

use std::path::{Path, PathBuf};

use imbolo_manifest::Manifest;

use crate::ScaffoldError;
use crate::resource::demo;
use crate::workspace::reversible;

/// Écrit `demo.rs` dans le module et met le câblage à jour. Rend les fichiers écrits ou complétés.
///
/// # Errors
///
/// En cas d'échec, le projet retrouve son état initial.
pub fn add(root: &Path, manifest: &Manifest, module: &str) -> Result<Vec<PathBuf>, ScaffoldError> {
    let content = demo::content(root, manifest, module)?;
    let source = Path::new("modules").join(module).join("src");
    reversible(root, |workspace| {
        workspace.create(&source.join("demo.rs"), &content)?;
        let library = source.join("lib.rs");
        workspace.replace(
            &library,
            "mod resources;\n",
            "pub mod demo;\nmod resources;\n",
        )?;
        workspace.save_manifest(manifest)
    })
}
