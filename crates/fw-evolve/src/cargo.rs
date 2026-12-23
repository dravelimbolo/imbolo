//! Modification des `Cargo.toml` écrits à la main.

use std::collections::BTreeSet;
use std::path::Path;

use toml_edit::{DocumentMut, InlineTable, Item, Table, TableLike, value};

use crate::{PlanError, Sources};

const SECTIONS: [&str; 3] = ["dependencies", "dev-dependencies", "build-dependencies"];

pub(crate) fn contract_crate(module: &str) -> String {
    format!("{module}-contract")
}

/// Déclare la crate d'un contrat pour tout le projet.
pub(crate) fn declare(sources: &mut Sources, module: &str) -> Result<(), PlanError> {
    edit(sources, Path::new("Cargo.toml"), |document| {
        let dependencies = document
            .get_mut("workspace")
            .and_then(|workspace| workspace.get_mut("dependencies"))
            .and_then(Item::as_table_like_mut)
            .ok_or("table workspace.dependencies absente")?;
        let mut dependency = InlineTable::new();
        dependency.insert("path", format!("contracts/{module}").into());
        insert(dependencies, &contract_crate(module), value(dependency));
        Ok(())
    })
}

/// Ajoute la crate d'un contrat aux dépendances d'une crate du projet.
pub(crate) fn depend(
    sources: &mut Sources,
    manifest: &Path,
    module: &str,
) -> Result<(), PlanError> {
    edit(sources, manifest, |document| {
        let dependencies = document
            .entry("dependencies")
            .or_insert(Item::Table(Table::new()))
            .as_table_like_mut()
            .ok_or("table dependencies invalide")?;
        insert(dependencies, &contract_crate(module), inherited());
        Ok(())
    })
}

/// Remplace la dépendance directe à un module par celle à son contrat.
pub(crate) fn swap(
    sources: &mut Sources,
    manifest: &Path,
    modules: &BTreeSet<String>,
) -> Result<(), PlanError> {
    edit(sources, manifest, |document| {
        for section in SECTIONS {
            let table = document.get_mut(section).and_then(Item::as_table_like_mut);
            let Some(table) = table else { continue };
            for module in modules {
                if table.contains_key(module) {
                    insert(table, &contract_crate(module), inherited());
                    table.remove(module);
                }
            }
        }
        Ok(())
    })
}

/// `Cargo.toml` d'un contrat, avec les seules dépendances du module qu'il utilise.
pub(crate) fn contract(
    sources: &Sources,
    manifest: &Path,
    module: &str,
    used: &BTreeSet<String>,
) -> Result<String, PlanError> {
    let mut document = parse(sources, manifest)?;
    let kept = ["package", "dependencies", "lints"];
    document
        .as_table_mut()
        .retain(|name, _| kept.contains(&name));
    document["package"]["name"] = value(contract_crate(module));
    if let Some(dependencies) = document
        .get_mut("dependencies")
        .and_then(Item::as_table_mut)
    {
        let own = contract_crate(module);
        dependencies.retain(|name, _| name != own && used.contains(&name.replace('-', "_")));
    }
    Ok(document.to_string())
}

fn inherited() -> Item {
    let mut table = Table::new();
    table.set_dotted(true);
    table["workspace"] = value(true);
    Item::Table(table)
}

/// Ajoute une entrée absente, à sa place si la table était triée.
fn insert(table: &mut dyn TableLike, name: &str, item: Item) {
    if table.contains_key(name) {
        return;
    }
    let names: Vec<_> = table.iter().map(|(name, _)| name.to_owned()).collect();
    table.insert(name, item);
    if names.is_sorted() {
        table.sort_values();
    }
}

fn parse(sources: &Sources, path: &Path) -> Result<DocumentMut, PlanError> {
    let text = sources.read(path)?;
    text.parse()
        .map_err(|error: toml_edit::TomlError| invalid(path, error.message()))
}

fn edit(
    sources: &mut Sources,
    path: &Path,
    change: impl FnOnce(&mut DocumentMut) -> Result<(), &'static str>,
) -> Result<(), PlanError> {
    let mut document = parse(sources, path)?;
    change(&mut document).map_err(|message| invalid(path, message))?;
    sources.write(path, document.to_string())
}

fn invalid(path: &Path, message: &str) -> PlanError {
    PlanError::Cargo {
        path: path.to_owned(),
        message: message.to_owned(),
    }
}
