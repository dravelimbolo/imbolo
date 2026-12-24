//! Modifications prévues dans les fichiers écrits à la main.

use std::collections::BTreeMap;
use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

use imbolo_codegen::Action;

use crate::PlanError;

/// Fichiers modifiés en mémoire. Rien n'est écrit avant [`Sources::apply`].
#[derive(Debug)]
pub struct Sources {
    root: PathBuf,
    /// `None` pour un fichier supprimé.
    files: BTreeMap<PathBuf, Option<String>>,
}

impl Sources {
    pub(crate) fn new(root: &Path) -> Self {
        Self {
            root: root.to_owned(),
            files: BTreeMap::new(),
        }
    }

    /// Texte prévu, ou texte actuel si le fichier n'est pas modifié.
    pub(crate) fn read(&self, path: &Path) -> Result<String, PlanError> {
        match self.files.get(path) {
            Some(Some(text)) => Ok(text.clone()),
            Some(None) => Err(failed(path)(ErrorKind::NotFound.into())),
            None => fs::read_to_string(self.root.join(path)).map_err(failed(path)),
        }
    }

    /// Prévoit un nouveau contenu, sans effet s'il est identique.
    pub(crate) fn write(&mut self, path: &Path, text: String) -> Result<(), PlanError> {
        let exists = self.root.join(path).exists() || self.files.contains_key(path);
        if !exists || self.read(path)? != text {
            self.files.insert(path.to_owned(), Some(text));
        }
        Ok(())
    }

    pub(crate) fn remove(&mut self, path: &Path) {
        self.files.insert(path.to_owned(), None);
    }

    /// Fichiers `.rs` d'un dossier, dans un ordre stable. Un dossier absent est vide.
    pub(crate) fn rust_files(&self, directory: &Path) -> Result<Vec<PathBuf>, PlanError> {
        let mut found = Vec::new();
        for path in list(&self.root, directory)? {
            let is_removed = matches!(self.files.get(&path), Some(None));
            if path.extension().is_some_and(|e| e == "rs") && !is_removed {
                found.push(path);
            }
        }
        Ok(found)
    }

    /// Copie les dossiers contrôlés, modifications comprises, pour y appliquer les règles.
    pub(crate) fn preview(&self, directories: &[&str]) -> Result<tempfile::TempDir, PlanError> {
        let copy = tempfile::tempdir().map_err(failed(Path::new("copie temporaire")))?;
        for directory in directories {
            for path in list(&self.root, Path::new(directory))? {
                let bytes = fs::read(self.root.join(&path)).map_err(failed(&path))?;
                save(copy.path(), &path, &bytes)?;
            }
        }
        self.apply(copy.path())?;
        Ok(copy)
    }

    /// Opérations prévues, triées par chemin.
    #[must_use]
    pub fn actions(&self) -> BTreeMap<PathBuf, Action> {
        let action = |(path, text): (&PathBuf, &Option<String>)| {
            let exists = self.root.join(path).exists();
            let action = match (text, exists) {
                (Some(_), true) => Action::Update,
                (Some(_), false) => Action::Create,
                (None, _) => Action::Delete,
            };
            (path.clone(), action)
        };
        self.files.iter().map(action).collect()
    }

    /// Écrit les fichiers prévus dans un projet.
    ///
    /// # Errors
    ///
    /// Renvoie une erreur si une écriture échoue.
    pub fn apply(&self, root: &Path) -> Result<(), PlanError> {
        for (path, text) in &self.files {
            if let Some(text) = text {
                save(root, path, text.as_bytes())?;
            } else {
                match fs::remove_file(root.join(path)) {
                    Err(error) if error.kind() != ErrorKind::NotFound => {
                        return Err(failed(path)(error));
                    }
                    _ => {}
                }
            }
        }
        Ok(())
    }
}

fn save(root: &Path, path: &Path, bytes: &[u8]) -> Result<(), PlanError> {
    let target = root.join(path);
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent).map_err(failed(path))?;
    }
    fs::write(target, bytes).map_err(failed(path))
}

/// Tous les fichiers d'un dossier, sans suivre les liens symboliques.
fn list(root: &Path, directory: &Path) -> Result<Vec<PathBuf>, PlanError> {
    let entries = match fs::read_dir(root.join(directory)) {
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        entries => entries.map_err(failed(directory))?,
    };
    let mut files = Vec::new();
    for entry in entries {
        let entry = entry.map_err(failed(directory))?;
        let path = directory.join(entry.file_name());
        let kind = entry.file_type().map_err(failed(&path))?;
        if kind.is_dir() && entry.file_name() != "target" {
            files.extend(list(root, &path)?);
        } else if kind.is_file() {
            files.push(path);
        }
    }
    files.sort();
    Ok(files)
}

fn failed(path: &Path) -> impl FnOnce(io::Error) -> PlanError {
    let path = path.to_owned();
    move |source| PlanError::Io { path, source }
}
