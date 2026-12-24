//! Lecture des fichiers Rust.

use std::fs;
use std::path::{Path, PathBuf};

use crate::AnalysisError;

/// Fichier Rust analysé.
pub(crate) struct Source {
    /// Chemin relatif à la racine du projet.
    pub path: PathBuf,
    /// Modules parents, par exemple `["adapters", "http"]`.
    pub module_path: Vec<String>,
    pub syntax: syn::File,
}

pub(crate) fn read(root: &Path, relative: &Path) -> Result<String, AnalysisError> {
    fs::read_to_string(root.join(relative)).map_err(|source| AnalysisError::Read {
        path: relative.to_owned(),
        source,
    })
}

/// Charge tous les fichiers Rust d'un dossier `src`, dans un ordre stable.
pub(crate) fn load(root: &Path, directory: &Path) -> Result<Vec<Source>, AnalysisError> {
    let base = directory.join("src");
    let mut files = Vec::new();
    collect(root, &base, &mut files)?;
    files.sort();
    files
        .into_iter()
        .map(|path| parse(root, &base, path))
        .collect()
}

fn collect(root: &Path, directory: &Path, files: &mut Vec<PathBuf>) -> Result<(), AnalysisError> {
    let failed = |source| AnalysisError::Read {
        path: directory.to_owned(),
        source,
    };
    for entry in fs::read_dir(root.join(directory)).map_err(failed)? {
        let entry = entry.map_err(failed)?;
        let path = directory.join(entry.file_name());
        if entry.file_type().map_err(failed)?.is_dir() {
            collect(root, &path, files)?;
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            files.push(path);
        }
    }
    Ok(())
}

fn parse(root: &Path, base: &Path, path: PathBuf) -> Result<Source, AnalysisError> {
    let text = read(root, &path)?;
    let syntax = syn::parse_file(&text).map_err(|error| AnalysisError::Syntax {
        path: path.clone(),
        line: error.span().start().line,
        message: error.to_string(),
    })?;
    let inside = path.strip_prefix(base).unwrap_or(&path).with_extension("");
    let mut module_path: Vec<String> = inside
        .iter()
        .map(|part| part.to_string_lossy().into_owned())
        .collect();
    if module_path
        .last()
        .is_some_and(|last| matches!(last.as_str(), "mod" | "lib" | "main"))
    {
        module_path.pop();
    }
    Ok(Source {
        path,
        module_path,
        syntax,
    })
}
