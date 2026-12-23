//! Écrans d'un nouveau projet.

use std::path::Path;

use fw_manifest::{InterfaceKind, Manifest, Theme};

use crate::workspace::{Workspace, reversible};
use crate::{ScaffoldError, client};

macro_rules! files {
    ($($path:literal from $source:literal),* $(,)?) => {
        [$((
            concat!("interface/", $path),
            include_str!(concat!("../templates/interface/", $source)),
        )),*]
    };
}

const SERVER: [(&str, &str); 8] = files![
    "Cargo.toml" from "Cargo.toml.txt",
    "askama.toml" from "askama.toml",
    "src/lib.rs" from "src/lib.rs.txt",
    "templates/composants.html" from "templates/composants.html",
    "templates/gabarits/page.html" from "templates/gabarits/page.html",
    "templates/accueil.html" from "templates/accueil.html",
    "templates/erreur.html" from "templates/erreur.html",
    "tests/contrastes.rs" from "tests/contrastes.rs.txt",
];
/// Apparence, la même pour toutes les interfaces.
const STYLES: [(&str, &str); 4] = files![
    "styles/tokens.css" from "styles/tokens.css",
    "styles/base.css" from "styles/base.css",
    "styles/composants.css" from "styles/composants.css",
    "styles/icone.svg" from "styles/icone.svg",
];
/// Version acceptée par les gabarits fournis.
const ASKAMA: &str = "0.16";
const APPLICATION_TEST: &str = include_str!("../templates/interface/app_test.rs.txt");

/// Ajoute les écrans au projet nommé `name`.
///
/// # Errors
///
/// En cas d'échec, le projet retrouve son état initial.
pub(crate) fn add(
    root: &Path,
    manifest: &mut Manifest,
    kind: InterfaceKind,
    name: &str,
) -> Result<(), ScaffoldError> {
    let mut changed = manifest.clone();
    changed.add_interface(kind, Theme::default())?;
    reversible(root, |workspace| {
        match kind {
            InterfaceKind::Server => {
                for (path, content) in SERVER.iter().chain(&STYLES) {
                    workspace.create(Path::new(path), &content.replace("{{name}}", name))?;
                }
                workspace.create(Path::new("app/tests/pages.rs"), APPLICATION_TEST)?;
                workspace.add_dependency("interface", "interface")?;
                workspace.add_external_dependency("askama", ASKAMA)?;
            }
            InterfaceKind::Angular | InterfaceKind::React | InterfaceKind::Vue => {
                client::write(workspace, &changed, kind, name)?
            }
        }
        workspace.save_manifest(&changed)
    })?;
    *manifest = changed;
    Ok(())
}

/// Écrit les styles d'un projet sans écrans rendus par le serveur, avec leur test.
pub(crate) fn write_styles(workspace: &mut Workspace<'_>) -> Result<(), ScaffoldError> {
    for (path, content) in STYLES {
        workspace.create(Path::new(path), content)?;
    }
    let test = include_str!("../templates/interface/tests/contrastes.rs.txt");
    let test = test.replace("../styles/", "../../interface/styles/");
    workspace.create(Path::new("app/tests/contrastes.rs"), &test)
}
