//! Écrans d'un nouveau projet.

use std::collections::BTreeMap;
use std::path::Path;

use imbolo_manifest::{InterfaceKind, Manifest, TemplateSyntax, Theme};

use crate::workspace::{Workspace, reversible};
use crate::{Options, ScaffoldError, client, theme};

macro_rules! files {
    ($($path:literal from $source:literal),* $(,)?) => {
        [$((
            concat!("interface/", $path),
            include_str!(concat!("../templates/interface/", $source)),
        )),*]
    };
}

pub(crate) const SERVER: [(&str, &str); 9] = files![
    "Cargo.toml" from "Cargo.toml.txt",
    "askama.toml" from "askama.toml",
    "src/lib.rs" from "src/lib.rs.txt",
    "src/theme.rs" from "src/theme.rs.txt",
    "templates/composants.html" from "templates/composants.html",
    "templates/gabarits/page.html" from "templates/gabarits/page.html",
    "templates/accueil.html" from "templates/accueil.html",
    "templates/erreur.html" from "templates/erreur.html",
    "tests/contrastes.rs" from "tests/contrastes.rs.txt",
];
/// Apparence, la même pour toutes les interfaces.
pub(crate) const STYLES: [(&str, &str); 5] = files![
    "styles/theme.css" from "styles/theme.css",
    "styles/tokens.css" from "styles/tokens.css",
    "styles/base.css" from "styles/base.css",
    "styles/composants.css" from "styles/composants.css",
    "styles/icone.svg" from "styles/icone.svg",
];
/// Version acceptée par les gabarits fournis.
const ASKAMA: &str = "0.16";
const APPLICATION_TEST: &str = include_str!("../templates/interface/app_test.rs.txt");

/// Crate qui traduit la syntaxe de Vue.
pub(crate) const TRANSLATOR: &str = "imbolo-template";
const HOME: &str = "interface/templates/accueil.html";
const VUE_HOME: (&str, &str) = (
    "interface/templates/accueil.vue.html",
    include_str!("../templates/interface/templates/accueil.vue.html"),
);
const HOME_TEMPLATE: &str = "#[derive(Template)]\n#[template(path = \"accueil.html\")]";

/// Remplace l'accueil par sa version à la syntaxe de Vue.
fn use_vue(files: &mut BTreeMap<&str, String>) {
    files.remove(HOME);
    files.insert(VUE_HOME.0, VUE_HOME.1.to_owned());
    for (path, from, to) in [
        (
            "interface/src/lib.rs",
            HOME_TEMPLATE,
            "#[imbolo_template::vue(\"accueil.vue.html\")]",
        ),
        (
            "interface/Cargo.toml",
            "imbolo-runtime.workspace = true\n",
            "imbolo-runtime.workspace = true\nimbolo-template.workspace = true\n",
        ),
    ] {
        if let Some(content) = files.get_mut(path) {
            *content = content.replace(from, to);
        }
    }
}

/// Ajoute les écrans à un nouveau projet.
///
/// # Errors
///
/// En cas d'échec, le projet retrouve son état initial.
pub(crate) fn add(
    root: &Path,
    manifest: &mut Manifest,
    kind: InterfaceKind,
    options: &Options,
) -> Result<(), ScaffoldError> {
    let (theme, name) = (options.theme, &*options.name);
    let is_vue = options.syntax == TemplateSyntax::Vue;
    let mut changed = manifest.clone();
    changed.add_interface(kind, theme)?;
    if is_vue {
        changed.set_template_syntax(options.syntax)?;
    }
    reversible(root, |workspace| {
        match kind {
            InterfaceKind::Server => {
                let files = theme::interface_files(kind, theme).into_iter();
                let files = files.chain(theme::style_files(theme));
                let mut files: BTreeMap<_, _> = files
                    .map(|(path, content)| (path, content.to_owned()))
                    .collect();
                if is_vue {
                    use_vue(&mut files);
                    workspace.add_framework_dependency(TRANSLATOR)?;
                }
                for (path, content) in files {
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
pub(crate) fn write_styles(
    workspace: &mut Workspace<'_>,
    theme: Theme,
) -> Result<(), ScaffoldError> {
    for (path, content) in theme::style_files(theme) {
        workspace.create(Path::new(path), content)?;
    }
    let test = include_str!("../templates/interface/tests/contrastes.rs.txt");
    let test = test.replace("../styles/", "../../interface/styles/");
    workspace.create(Path::new("app/tests/contrastes.rs"), &test)
}
