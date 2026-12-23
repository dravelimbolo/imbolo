//! Lecture des fichiers d'un module dont l'origine n'est pas sûre.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use super::refused;
use crate::ScaffoldError;

/// Refuse un lien, qui pourrait désigner un fichier privé de la machine.
fn metadata(source: &Path, path: &Path) -> Result<fs::Metadata, ScaffoldError> {
    let found = fs::symlink_metadata(source.join(path)).map_err(|source| ScaffoldError::Io {
        path: path.to_owned(),
        source,
    })?;
    if found.is_symlink() {
        return Err(refused(format!("{} est un lien", path.display())));
    }
    Ok(found)
}

pub(super) fn text(source: &Path, path: &Path) -> Result<String, ScaffoldError> {
    if !metadata(source, path)?.is_file() {
        return Err(refused(format!("{} n'est pas un fichier", path.display())));
    }
    let bytes = fs::read(source.join(path)).map_err(|source| ScaffoldError::Io {
        path: path.to_owned(),
        source,
    })?;
    String::from_utf8(bytes).map_err(|_| refused(format!("{} n'est pas du texte", path.display())))
}

/// Lit le module et son contrat, s'il en a un dans une crate séparée.
pub(super) fn collect(
    source: &Path,
    name: &str,
) -> Result<BTreeMap<PathBuf, String>, ScaffoldError> {
    let mut files = BTreeMap::new();
    for parent in ["modules", "contracts"] {
        let directory = Path::new(parent).join(name);
        if parent == "contracts" && fs::symlink_metadata(source.join(&directory)).is_err() {
            continue;
        }
        metadata(source, Path::new(parent))?;
        visit(source, &directory, &mut files)?;
    }
    Ok(files)
}

fn visit(
    source: &Path,
    directory: &Path,
    files: &mut BTreeMap<PathBuf, String>,
) -> Result<(), ScaffoldError> {
    metadata(source, directory)?;
    let failed = |source| ScaffoldError::Io {
        path: directory.to_owned(),
        source,
    };
    for entry in fs::read_dir(source.join(directory)).map_err(failed)? {
        let name = entry.map_err(failed)?.file_name();
        // Un caractère de contrôle pourrait modifier ce que le terminal affiche.
        let name = name
            .to_str()
            .filter(|name| !name.chars().any(char::is_control))
            .ok_or_else(|| refused(format!("nom illisible dans {}", directory.display())))?;
        let path = directory.join(name);
        if metadata(source, &path)?.is_dir() {
            visit(source, &path, files)?;
        } else {
            files.insert(path.clone(), text(source, &path)?);
        }
    }
    Ok(())
}
