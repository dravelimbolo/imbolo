//! Écriture réversible dans un projet existant.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use fw_codegen::Changes;
use fw_manifest::{FILE_NAME, Manifest};
use toml_edit::{DocumentMut, InlineTable, Item, value};

use super::Resource;
use super::render::{self, render};
use crate::{ScaffoldError, write};

/// Projet en cours de modification, avec de quoi revenir en arrière.
pub(super) struct Workspace<'a> {
    root: &'a Path,
    /// Contenu d'origine, `None` pour un fichier créé.
    originals: BTreeMap<PathBuf, Option<Vec<u8>>>,
}

impl<'a> Workspace<'a> {
    pub fn new(root: &'a Path) -> Self {
        Self {
            root,
            originals: BTreeMap::new(),
        }
    }

    pub fn files(&self) -> Vec<PathBuf> {
        self.originals.keys().cloned().collect()
    }

    /// Rend au projet son état initial, sans toucher aux autres fichiers.
    pub fn restore(&self) {
        for (path, original) in &self.originals {
            let path = self.root.join(path);
            let restored = match original {
                Some(content) => fs::write(&path, content),
                None => fs::remove_file(&path),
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

    fn read(&self, path: &Path) -> Result<String, ScaffoldError> {
        fs::read_to_string(self.root.join(path)).map_err(|source| ScaffoldError::Io {
            path: path.to_owned(),
            source,
        })
    }

    fn exists(&self, path: &Path) -> bool {
        self.root.join(path).exists()
    }

    fn save(&mut self, path: &Path, content: &str) -> Result<(), ScaffoldError> {
        let original = fs::read(self.root.join(path)).ok();
        self.originals.entry(path.to_owned()).or_insert(original);
        write(&self.root.join(path), content)
    }

    fn create(&mut self, path: &Path, content: &str) -> Result<(), ScaffoldError> {
        if self.exists(path) {
            return Err(ScaffoldError::FileExists(path.to_owned()));
        }
        let is_rust = path.extension().is_some_and(|extension| extension == "rs");
        if is_rust {
            let formatted = fw_codegen::format_rust(self.root, content)?;
            return self.save(path, &formatted);
        }
        self.save(path, content)
    }

    /// Ajoute `pub mod <nom>;` à un fichier de module, sans modifier le reste.
    fn declare(&mut self, path: &Path, name: &str, title: &str) -> Result<(), ScaffoldError> {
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
        self.save(path, &fw_codegen::format_rust(self.root, &text)?)
    }
}

pub(super) fn write_resource(
    workspace: &mut Workspace<'_>,
    manifest: &Manifest,
    resource: &Resource,
    date: &str,
) -> Result<(), ScaffoldError> {
    let name = resource.snake_name();
    let module = Path::new("modules").join(&resource.module);
    let source = module.join("src");
    let fill = |template| render(template, resource, date);
    if !manifest.modules().contains_key(&resource.module) {
        workspace.create(&module.join("Cargo.toml"), &fill(render::CARGO))?;
        workspace.create(&source.join("lib.rs"), &fill(render::LIBRARY))?;
        register(workspace, &resource.module)?;
    } else if manifest.modules()[&resource.module].resources.is_empty() {
        return Err(ScaffoldError::InvalidResource(format!(
            "le module « {} » a été écrit à la main : choisir un autre module",
            resource.module
        )));
    }
    let layers = [
        ("domain", "Règles métier.", render::DOMAIN),
        ("application", "Cas d'usage.", render::APPLICATION),
        ("adapters/persistence", "Stockage.", render::PERSISTENCE),
        ("adapters/http", "URL publiques.", render::HTTP),
    ];
    for (layer, title, template) in layers {
        let directory = source.join(layer);
        workspace.create(&directory.join(format!("{name}.rs")), &fill(template))?;
        workspace.declare(&directory.join("mod.rs"), &name, title)?;
        if let Some(adapter) = layer.strip_prefix("adapters/") {
            let parent = source.join("adapters/mod.rs");
            workspace.declare(&parent, adapter, "Adaptateurs du module.")?;
        }
    }
    let test = format!("app/tests/{}_{}.rs", resource.module, resource.plural);
    workspace.create(Path::new(&test), &fill(render::TEST))?;

    let mut manifest = manifest.clone();
    manifest.add_resource(&resource.module, &name, resource.database)?;
    workspace.save(Path::new(FILE_NAME), &manifest.to_string())?;
    update_generated(workspace, &manifest)
}

fn update_generated(
    workspace: &mut Workspace<'_>,
    manifest: &Manifest,
) -> Result<(), ScaffoldError> {
    let root = workspace.root;
    let changes = Changes::compute(root, fw_codegen::generate(root, manifest)?)?;
    let ledger = PathBuf::from(fw_codegen::LEDGER_PATH);
    for path in changes.actions().keys().chain([&ledger]) {
        let original = fs::read(root.join(path)).ok();
        workspace.originals.entry(path.clone()).or_insert(original);
    }
    changes.apply(root)?;
    Ok(())
}

/// Déclare la crate du module dans le workspace.
fn register(workspace: &mut Workspace<'_>, module: &str) -> Result<(), ScaffoldError> {
    let path = Path::new("Cargo.toml");
    let invalid =
        |message: String| ScaffoldError::InvalidResource(format!("Cargo.toml : {message}"));
    let mut document: DocumentMut = workspace
        .read(path)?
        .parse()
        .map_err(|e: toml_edit::TomlError| invalid(e.to_string()))?;
    let dependencies = document
        .get_mut("workspace")
        .and_then(|workspace| workspace.get_mut("dependencies"))
        .and_then(Item::as_table_mut)
        .ok_or_else(|| invalid("table workspace.dependencies absente".to_owned()))?;
    if dependencies.contains_key(module) {
        return Err(invalid(format!("la dépendance « {module} » existe déjà")));
    }
    let mut dependency = InlineTable::new();
    dependency.insert("path", format!("modules/{module}").into());
    dependencies.insert(module, value(dependency));
    workspace.save(path, &document.to_string())
}
