//! Apparence du projet, changée sans toucher aux écrans.

mod packages;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use imbolo_manifest::{InterfaceKind, Manifest, Theme};

use crate::workspace::reversible;
use crate::{ScaffoldError, client, interface};

pub(crate) type Files = &'static [(&'static str, &'static str)];
/// Paquets npm du client. Le développeur y ajoute les siens.
pub const PACKAGE: &str = "client/package.json";
const LOCK: &str = "client/package-lock.json";

/// Contenu de chaque fichier, rangé par chemin dans le projet.
pub(crate) type Contents = BTreeMap<&'static str, &'static str>;

macro_rules! files {
    ($directory:literal: $($path:literal from $source:literal),* $(,)?) => {
        &[$((
            $path,
            include_str!(concat!("../templates/themes/", $directory, "/", $source)),
        )),*]
    };
}

/// Ce qu'un thème remplace. Tout le reste est commun.
#[derive(Default)]
struct Overrides {
    /// Pour toutes les interfaces.
    styles: Files,
    /// Pour les pages du serveur.
    server: Files,
    /// Pour un client, quel que soit son framework.
    client: Files,
    react: Files,
    vue: Files,
    angular: Files,
}

const BOOTSTRAP: Files = files![
    "bootstrap":
    "interface/styles/theme.css" from "styles/theme.css",
    "interface/styles/tokens.css" from "tokens.css",
    "interface/styles/bootstrap/accordeon-ouvert.svg" from "styles/bootstrap/accordeon-ouvert.svg",
    "interface/styles/bootstrap/accordeon-sombre.svg" from "styles/bootstrap/accordeon-sombre.svg",
    "interface/styles/bootstrap/accordeon.svg" from "styles/bootstrap/accordeon.svg",
    "interface/styles/bootstrap/bascule-active.svg" from "styles/bootstrap/bascule-active.svg",
    "interface/styles/bootstrap/bascule-focus.svg" from "styles/bootstrap/bascule-focus.svg",
    "interface/styles/bootstrap/bascule-sombre.svg" from "styles/bootstrap/bascule-sombre.svg",
    "interface/styles/bootstrap/bascule.svg" from "styles/bootstrap/bascule.svg",
    "interface/styles/bootstrap/coche.svg" from "styles/bootstrap/coche.svg",
    "interface/styles/bootstrap/fermer.svg" from "styles/bootstrap/fermer.svg",
    "interface/styles/bootstrap/incorrect.svg" from "styles/bootstrap/incorrect.svg",
    "interface/styles/bootstrap/menu-sombre.svg" from "styles/bootstrap/menu-sombre.svg",
    "interface/styles/bootstrap/menu.svg" from "styles/bootstrap/menu.svg",
    "interface/styles/bootstrap/partiel.svg" from "styles/bootstrap/partiel.svg",
    "interface/styles/bootstrap/point.svg" from "styles/bootstrap/point.svg",
    "interface/styles/bootstrap/precedent.svg" from "styles/bootstrap/precedent.svg",
    "interface/styles/bootstrap/select-sombre.svg" from "styles/bootstrap/select-sombre.svg",
    "interface/styles/bootstrap/select.svg" from "styles/bootstrap/select.svg",
    "interface/styles/bootstrap/suivant.svg" from "styles/bootstrap/suivant.svg",
    "interface/styles/bootstrap/valide.svg" from "styles/bootstrap/valide.svg",
];

const MATERIAL_REACT: Files = files![
    "material/react":
    "client/package.json" from "package.json",
    "client/package-lock.json" from "package-lock.json",
    "client/index.html" from "index.html",
    "client/src/ui/Alerte.tsx" from "Alerte.tsx",
    "client/src/ui/Bouton.tsx" from "Bouton.tsx",
    "client/src/ui/Carte.tsx" from "Carte.tsx",
    "client/src/ui/Champ.tsx" from "Champ.tsx",
    "client/src/ui/EtatVide.tsx" from "EtatVide.tsx",
    "client/src/ui/Tableau.tsx" from "Tableau.tsx",
    "client/src/ui/Theme.tsx" from "Theme.tsx",
];

const MATERIAL_VUE: Files = files![
    "material/vue":
    "client/package.json" from "package.json",
    "client/package-lock.json" from "package-lock.json",
    "client/index.html" from "index.html",
    "client/vite.config.ts" from "vite.config.ts",
    "client/src/ui/Alerte.vue" from "Alerte.vue",
    "client/src/ui/Bouton.vue" from "Bouton.vue",
    "client/src/ui/Carte.vue" from "Carte.vue",
    "client/src/ui/Case.vue" from "Case.vue",
    "client/src/ui/Champ.vue" from "Champ.vue",
    "client/src/ui/Choix.vue" from "Choix.vue",
    "client/src/ui/EtatVide.vue" from "EtatVide.vue",
    "client/src/ui/LienBouton.vue" from "LienBouton.vue",
    "client/src/ui/ListeDeroulante.vue" from "ListeDeroulante.vue",
    "client/src/ui/OuiNon.vue" from "OuiNon.vue",
    "client/src/ui/Tableau.vue" from "Tableau.vue",
    "client/src/ui/Zone.vue" from "Zone.vue",
    "client/src/ui/looks.ts" from "looks.ts",
    "client/src/ui/styles.css" from "styles.css",
    "client/src/ui/theme.ts" from "theme.ts",
];

const MATERIAL_ANGULAR: Files = files![
    "material/angular":
    "client/package.json" from "package.json",
    "client/package-lock.json" from "package-lock.json",
    "client/src/index.html" from "index.html",
    "client/src/ui/bouton.ts" from "bouton.ts",
    "client/src/ui/carte.ts" from "carte.ts",
    "client/src/ui/champ.ts" from "champ.ts",
    "client/src/ui/etat-vide.ts" from "etat-vide.ts",
    "client/src/ui/styles.css" from "styles.css",
];

const RIVER: Files = files![
    "riviere":
    "interface/styles/theme.css" from "styles/theme.css",
    "interface/styles/tokens.css" from "tokens.css",
    "interface/styles/riviere/paysage.svg" from "styles/riviere/paysage.svg",
    "interface/styles/riviere/boite.svg" from "styles/riviere/boite.svg",
    "interface/styles/riviere/rive.svg" from "styles/riviere/rive.svg",
    "interface/styles/riviere/symbole.svg" from "styles/riviere/symbole.svg",
];

fn tailwind() -> Overrides {
    Overrides {
        styles: files!["tailwind": "interface/styles/tokens.css" from "tokens.css"],
        client: files![
            "tailwind/client":
            "client/src/ui/classes.ts" from "classes.ts",
            "client/src/ui/styles.css" from "styles.css",
        ],
        react: files![
            "tailwind/react":
            "client/package.json" from "package.json",
            "client/package-lock.json" from "package-lock.json",
            "client/vite.config.ts" from "vite.config.ts",
        ],
        vue: files![
            "tailwind/vue":
            "client/package.json" from "package.json",
            "client/package-lock.json" from "package-lock.json",
            "client/vite.config.ts" from "vite.config.ts",
        ],
        angular: files![
            "tailwind/angular":
            "client/package.json" from "package.json",
            "client/package-lock.json" from "package-lock.json",
            "client/.postcssrc.json" from "postcssrc.json",
        ],
        ..Overrides::default()
    }
}

fn overrides(theme: Theme) -> Overrides {
    match theme {
        Theme::River => Overrides {
            styles: RIVER,
            server: files!["riviere": "interface/src/theme.rs" from "serveur/theme.rs.txt"],
            ..Overrides::default()
        },
        Theme::Neutral => Overrides::default(),
        Theme::Register => Overrides {
            styles: files!["registre": "interface/styles/tokens.css" from "tokens.css"],
            ..Overrides::default()
        },
        Theme::Pebble => Overrides {
            styles: files!["galet": "interface/styles/tokens.css" from "tokens.css"],
            ..Overrides::default()
        },
        Theme::Bootstrap => Overrides {
            styles: BOOTSTRAP,
            server: files![
                "bootstrap":
                "interface/src/theme.rs" from "serveur/theme.rs.txt",
                "interface/templates/composants.html" from "serveur/composants.html",
            ],
            client: files!["bootstrap": "client/src/ui/classes.ts" from "client/classes.ts"],
            ..Overrides::default()
        },
        Theme::Tailwind => tailwind(),
        Theme::Material => Overrides {
            styles: files![
                "material":
                "interface/styles/theme.css" from "theme.css",
                "interface/styles/tokens.css" from "tokens.css",
            ],
            react: MATERIAL_REACT,
            vue: MATERIAL_VUE,
            angular: MATERIAL_ANGULAR,
            ..Overrides::default()
        },
    }
}

/// Styles communs, avec ceux du thème.
pub(crate) fn style_files(theme: Theme) -> Contents {
    let files = interface::STYLES.iter().chain(overrides(theme).styles);
    files.copied().collect()
}

/// Fichiers d'une interface, sans les styles communs.
pub(crate) fn interface_files(kind: InterfaceKind, theme: Theme) -> Contents {
    let theme = overrides(theme);
    let (mut files, own): (Contents, Files) = match kind {
        InterfaceKind::Server => (interface::SERVER.iter().copied().collect(), theme.server),
        InterfaceKind::React => (client::project_files(kind), theme.react),
        InterfaceKind::Vue => (client::project_files(kind), theme.vue),
        InterfaceKind::Angular => (client::project_files(kind), theme.angular),
    };
    if kind.is_client() {
        files.extend(theme.client.iter().copied());
    }
    files.extend(own.iter().copied());
    files
}

/// Tous les fichiers dont le contenu peut dépendre du thème.
fn themed_files(manifest: &Manifest, theme: Theme) -> Contents {
    let interface = manifest.interface();
    let kinds = interface.into_iter().flat_map(|found| &found.clients);
    let mut files = style_files(theme);
    for kind in kinds {
        files.extend(interface_files(*kind, theme));
    }
    files
}

/// Change le thème d'un projet. Rend les fichiers modifiés.
///
/// # Errors
///
/// Rien n'est modifié si le projet n'a pas d'écrans, ou si le développeur a personnalisé
/// un fichier que le thème doit remplacer.
pub fn change(
    root: &Path,
    manifest: &Manifest,
    theme: Theme,
) -> Result<Vec<PathBuf>, ScaffoldError> {
    let Some(interface) = manifest.interface() else {
        return Err(ScaffoldError::MissingScreens);
    };
    let name = imbolo_codegen::application_name(root)?;
    let fill = |content: &str| content.replace("{{name}}", &name);
    let (old, new) = (
        themed_files(manifest, interface.theme),
        themed_files(manifest, theme),
    );
    let paths = old.keys().chain(new.keys());
    let mut paths: Vec<_> = paths
        .copied()
        .filter(|path| old.get(path) != new.get(path))
        .collect();
    paths.sort_unstable();
    paths.dedup();
    let mut changed = manifest.clone();
    changed.set_theme(theme)?;
    let original = |path: &str| old.get(path).copied().map(fill);
    let has_own_packages = [PACKAGE, LOCK].iter().any(|path| {
        paths.contains(path) && fs::read_to_string(root.join(path)).ok() != original(path)
    });
    if has_own_packages {
        paths.retain(|path| ![PACKAGE, LOCK].contains(path));
    }
    reversible(root, |workspace| {
        let is_customized = |path: &&&str| {
            let found = workspace.read(Path::new(path)).ok();
            found != original(path)
        };
        let customized: Vec<_> = paths.iter().filter(is_customized).collect();
        if !customized.is_empty() {
            let customized = customized.into_iter().map(PathBuf::from).collect();
            return Err(ScaffoldError::CustomizedTheme(customized));
        }
        for path in &paths {
            let path = Path::new(path);
            match new.get(path.to_str().unwrap_or_default()) {
                Some(content) => workspace.overwrite(path, &fill(content))?,
                None => workspace.remove(path)?,
            }
        }
        if has_own_packages {
            let path = Path::new(PACKAGE);
            let package = workspace.read(path)?;
            let package = packages::exchange(&package, old[PACKAGE], new[PACKAGE]);
            let package =
                package.ok_or_else(|| ScaffoldError::CustomizedTheme(vec![path.into()]))?;
            workspace.overwrite(path, &package)?;
        }
        workspace.save_manifest(&changed)
    })
}

/// Contrôle fourni aux projets, appliqué ici à tous les thèmes.
#[cfg(test)]
#[path = "../templates/interface/tests/contrastes.rs.txt"]
mod contrast;

#[cfg(test)]
mod tests {
    use super::*;

    /// Noms des variables.
    fn names(css: &str) -> Vec<&str> {
        let lines = css.lines().filter_map(|line| line.trim().split_once(':'));
        let names = lines.map(|(name, _)| name);
        let mut names: Vec<_> = names.filter(|name| name.starts_with("--")).collect();
        // Le mode sombre reprend les mêmes noms. Un thème peut n'avoir qu'un mode.
        names.sort_unstable();
        names.dedup();
        names
    }

    #[test]
    fn chaque_theme_est_complet_et_lisible() {
        let tokens = |theme| style_files(theme)["interface/styles/tokens.css"];
        let neutral = names(tokens(Theme::Neutral));
        for theme in Theme::ALL {
            let css = tokens(theme);
            assert_eq!(names(css), neutral, "{}", theme.as_str());
            contrast::check(css);
        }
    }
}
