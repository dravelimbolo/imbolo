//! Apparence du projet, changée sans toucher aux écrans.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use fw_manifest::{InterfaceKind, Manifest, Theme};

use crate::workspace::reversible;
use crate::{ScaffoldError, client, interface};

pub(crate) type Files = &'static [(&'static str, &'static str)];
/// Contenu de chaque fichier, rangé par chemin dans le projet.
pub(crate) type Contents = BTreeMap<&'static str, &'static str>;

macro_rules! tokens {
    ($theme:literal) => {
        &[(
            "interface/styles/tokens.css",
            include_str!(concat!("../templates/themes/", $theme, "/tokens.css")),
        )]
    };
}

/// Styles d'un thème, les mêmes pour toutes les interfaces.
fn styles(theme: Theme) -> Files {
    match theme {
        Theme::Neutral => &[],
        Theme::Register => tokens!("registre"),
        Theme::Pebble => tokens!("galet"),
    }
}

/// Styles communs, avec ceux du thème.
pub(crate) fn style_files(theme: Theme) -> Contents {
    let files = interface::STYLES.iter().chain(styles(theme));
    files.copied().collect()
}

/// Fichiers d'une interface, sans les styles communs.
pub(crate) fn interface_files(kind: InterfaceKind) -> Contents {
    match kind {
        InterfaceKind::Server => interface::SERVER.iter().copied().collect(),
        InterfaceKind::Angular | InterfaceKind::React | InterfaceKind::Vue => {
            client::project_files(kind)
        }
    }
}

/// Tous les fichiers dont le contenu peut dépendre du thème.
fn themed_files(manifest: &Manifest, theme: Theme) -> Contents {
    let interface = manifest.interface();
    let kinds = interface.into_iter().flat_map(|found| &found.clients);
    let mut files = style_files(theme);
    for kind in kinds {
        files.extend(interface_files(*kind));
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
    let name = fw_codegen::application_name(root)?;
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
    reversible(root, |workspace| {
        let is_customized = |path: &&&str| {
            let found = workspace.read(Path::new(path)).ok();
            found != old.get(**path).copied().map(fill)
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

    /// Noms des variables, dans l'ordre du fichier.
    fn names(css: &str) -> Vec<&str> {
        let lines = css.lines().filter_map(|line| line.trim().split_once(':'));
        let names = lines.map(|(name, _)| name);
        names.filter(|name| name.starts_with("--")).collect()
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
