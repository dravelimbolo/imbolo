//! Écriture réversible dans un projet existant.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use imbolo_codegen::Changes;
use imbolo_manifest::{FILE_NAME, Manifest};
use toml_edit::{DocumentMut, InlineTable, Item, Table, value};

use crate::{ScaffoldError, write};

/// Projet en cours de modification, avec de quoi revenir en arrière.
pub(crate) struct Workspace<'a> {
    root: &'a Path,
    /// Contenu d'origine, `None` pour un fichier créé.
    originals: BTreeMap<PathBuf, Option<Vec<u8>>>,
}

impl<'a> Workspace<'a> {
    fn new(root: &'a Path) -> Self {
        Self {
            root,
            originals: BTreeMap::new(),
        }
    }

    pub(crate) fn root(&self) -> &'a Path {
        self.root
    }

    fn files(&self) -> Vec<PathBuf> {
        self.originals.keys().cloned().collect()
    }

    /// Rend au projet son état initial, sans toucher aux autres fichiers.
    fn restore(&self) {
        for (path, original) in &self.originals {
            let path = self.root.join(path);
            let restored = match original {
                // Le dossier a pu disparaître avec son dernier fichier.
                Some(content) => path
                    .parent()
                    .map_or(Ok(()), fs::create_dir_all)
                    .and_then(|()| fs::write(&path, content)),
                None if path.exists() => fs::remove_file(&path),
                None => Ok(()),
            };
            if let Err(error) = restored {
                eprintln!("{} : restauration impossible : {error}", path.display());
            }
            // Seuls les dossiers devenus vides disparaissent.
            for directory in path.ancestors().skip(1).take_while(|d| *d != self.root) {
                if original.is_some() || fs::remove_dir(directory).is_err() {
                    break;
                }
            }
        }
    }

    pub(crate) fn read(&self, path: &Path) -> Result<String, ScaffoldError> {
        fs::read_to_string(self.root.join(path)).map_err(|source| ScaffoldError::Io {
            path: path.to_owned(),
            source,
        })
    }

    pub(crate) fn exists(&self, path: &Path) -> bool {
        self.root.join(path).exists()
    }

    fn save(&mut self, path: &Path, content: &str) -> Result<(), ScaffoldError> {
        let target = imbolo_codegen::resolve(self.root, path)?;
        let original = fs::read(&target).ok();
        self.originals.entry(path.to_owned()).or_insert(original);
        write(&target, content)
    }

    /// Retient l'état d'un fichier qu'un autre programme va modifier.
    pub(crate) fn protect(&mut self, path: &Path) {
        let original = fs::read(self.root.join(path)).ok();
        self.originals.entry(path.to_owned()).or_insert(original);
    }

    /// Remplace un fichier fourni, dont l'appelant a vérifié le contenu.
    pub(crate) fn overwrite(&mut self, path: &Path, content: &str) -> Result<(), ScaffoldError> {
        self.save(path, content)
    }

    /// Supprime un fichier fourni, dont l'appelant a vérifié le contenu.
    pub(crate) fn remove(&mut self, path: &Path) -> Result<(), ScaffoldError> {
        let failed = |source| ScaffoldError::Io {
            path: path.to_owned(),
            source,
        };
        let target = imbolo_codegen::resolve(self.root, path)?;
        let original = fs::read(&target).map_err(failed)?;
        self.originals
            .entry(path.to_owned())
            .or_insert(Some(original));
        fs::remove_file(&target).map_err(failed)?;
        // Un dossier qui contient encore des fichiers est gardé.
        if let Some(directory) = target.parent() {
            let _ = fs::remove_dir(directory);
        }
        Ok(())
    }

    pub(crate) fn create(&mut self, path: &Path, content: &str) -> Result<(), ScaffoldError> {
        if self.exists(path) {
            return Err(ScaffoldError::FileExists(path.to_owned()));
        }
        let is_rust = path.extension().is_some_and(|extension| extension == "rs");
        if is_rust {
            let formatted = imbolo_codegen::format_rust(self.root, content)?;
            return self.save(path, &formatted);
        }
        self.save(path, content)
    }

    /// Ajoute `pub mod <nom>;` à un fichier de module, sans modifier le reste.
    pub(crate) fn declare(
        &mut self,
        path: &Path,
        name: &str,
        title: &str,
    ) -> Result<(), ScaffoldError> {
        let text = if self.exists(path) {
            self.read(path)?
        } else {
            format!("//! {title}\n\n")
        };
        let syntax = syn::parse_file(&text).map_err(|error| {
            ScaffoldError::InvalidResource(format!("{} : {error}", path.display()))
        })?;
        let declared = syntax
            .items
            .iter()
            .any(|item| matches!(item, syn::Item::Mod(module) if module.ident == name));
        if declared {
            return Ok(());
        }
        let separator = if text.ends_with('\n') { "" } else { "\n" };
        let text = format!("{text}{separator}pub mod {name};\n");
        self.save(path, &imbolo_codegen::format_rust(self.root, &text)?)
    }

    /// Enregistre le manifeste et met le câblage à jour.
    pub(crate) fn save_manifest(&mut self, manifest: &Manifest) -> Result<(), ScaffoldError> {
        self.save(Path::new(FILE_NAME), &manifest.to_string())?;
        let changes = Changes::compute(self.root, imbolo_codegen::generate(self.root, manifest)?)?;
        let ledger = PathBuf::from(imbolo_codegen::LEDGER_PATH);
        for path in changes.actions().keys().chain([&ledger]) {
            let original = fs::read(self.root.join(path)).ok();
            self.originals.entry(path.clone()).or_insert(original);
        }
        changes.apply(self.root)?;
        Ok(())
    }

    /// Déclare une crate du projet dans le workspace.
    pub(crate) fn add_dependency(&mut self, name: &str, path: &str) -> Result<(), ScaffoldError> {
        self.edit_dependencies(|dependencies| {
            if dependencies.contains_key(name) {
                return Err(invalid(&format!("la dépendance « {name} » existe déjà")));
            }
            let mut dependency = InlineTable::new();
            dependency.insert("path", path.into());
            dependencies.insert(name, value(dependency));
            Ok(())
        })
    }

    /// Déclare une crate publiée. Une version déjà choisie par le développeur est gardée.
    pub(crate) fn add_external_dependency(
        &mut self,
        name: &str,
        version: &str,
    ) -> Result<(), ScaffoldError> {
        self.edit_dependencies(|dependencies| {
            if !dependencies.contains_key(name) {
                dependencies.insert(name, value(version));
            }
            Ok(())
        })
    }

    /// Déclare une crate avec ses réglages, sauf si le projet la connaît déjà.
    pub(crate) fn add_missing_dependency(
        &mut self,
        name: &str,
        item: &Item,
    ) -> Result<(), ScaffoldError> {
        self.edit_dependencies(|dependencies| {
            if !dependencies.contains_key(name) {
                dependencies.insert(name, item.clone());
            }
            Ok(())
        })
    }

    /// Indique si le projet déclare déjà cette crate.
    pub(crate) fn has_dependency(&self, name: &str) -> Result<bool, ScaffoldError> {
        let document = self.read(Path::new("Cargo.toml"))?.parse();
        let document: DocumentMut =
            document.map_err(|error: toml_edit::TomlError| invalid(&error.to_string()))?;
        let dependencies = &document["workspace"]["dependencies"];
        Ok(dependencies.get(name).is_some())
    }

    /// Remplace un texte présent une seule fois. Le reste du fichier ne change pas.
    pub(crate) fn replace(
        &mut self,
        path: &Path,
        from: &str,
        to: &str,
    ) -> Result<(), ScaffoldError> {
        let text = self.read(path)?;
        if text.matches(from).count() != 1 {
            return Err(ScaffoldError::Customized {
                path: path.to_owned(),
                line: to.trim().to_owned(),
            });
        }
        let text = text.replace(from, to);
        let is_rust = path.extension().is_some_and(|extension| extension == "rs");
        let text = if is_rust {
            imbolo_codegen::format_rust(self.root, &text)?
        } else {
            text
        };
        self.save(path, &text)
    }

    /// Déclare une crate du framework, prise au même endroit que `imbolo-runtime`.
    pub(crate) fn add_framework_dependency(&mut self, name: &str) -> Result<(), ScaffoldError> {
        self.edit_dependencies(|dependencies| {
            if dependencies.contains_key(name) {
                return Ok(());
            }
            let runtime = dependencies.get("imbolo-runtime").cloned();
            let mut dependency = runtime.ok_or_else(|| invalid("imbolo-runtime est absent"))?;
            let path = dependency
                .get("path")
                .and_then(Item::as_str)
                .map(PathBuf::from);
            if let Some(path) = path {
                dependency["path"] = value(path.with_file_name(name).to_string_lossy().as_ref());
            }
            dependencies.insert(name, dependency);
            Ok(())
        })
    }

    fn edit_dependencies(
        &mut self,
        edit: impl FnOnce(&mut Table) -> Result<(), ScaffoldError>,
    ) -> Result<(), ScaffoldError> {
        let path = Path::new("Cargo.toml");
        let document = self.read(path)?.parse();
        let mut document: DocumentMut =
            document.map_err(|error: toml_edit::TomlError| invalid(&error.to_string()))?;
        let dependencies = document
            .get_mut("workspace")
            .and_then(|workspace| workspace.get_mut("dependencies"))
            .and_then(Item::as_table_mut)
            .ok_or_else(|| invalid("table workspace.dependencies absente"))?;
        edit(dependencies)?;
        self.save(path, &document.to_string())
    }
}

fn invalid(message: &str) -> ScaffoldError {
    ScaffoldError::InvalidResource(format!("Cargo.toml : {message}"))
}

/// Exécute des écritures et les défait toutes si l'une échoue. Rend les fichiers concernés.
pub(crate) fn reversible(
    root: &Path,
    write: impl FnOnce(&mut Workspace<'_>) -> Result<(), ScaffoldError>,
) -> Result<Vec<PathBuf>, ScaffoldError> {
    let mut workspace = Workspace::new(root);
    let outcome = write(&mut workspace);
    if outcome.is_err() {
        workspace.restore();
    }
    outcome.map(|()| workspace.files())
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    /// Un dépôt reçu d'un tiers peut remplacer un dossier par un lien vers un autre.
    #[test]
    fn n_ecrit_pas_a_travers_un_lien() {
        let (project, outside) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        fs::create_dir(project.path().join("app")).unwrap();
        std::os::unix::fs::symlink(outside.path(), project.path().join("app/tests")).unwrap();
        let written = reversible(project.path(), |workspace| {
            workspace.create(Path::new("app/tests/essai.txt"), "texte")
        });
        assert!(matches!(written, Err(ScaffoldError::Codegen(_))));
        assert_eq!(fs::read_dir(outside.path()).unwrap().count(), 0);
    }
}
