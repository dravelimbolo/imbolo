//! Crates dont un module a besoin.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use toml_edit::{DocumentMut, Item, TableLike};

use super::refused;
use crate::ScaffoldError;
use crate::workspace::Workspace;

const SECTIONS: [&str; 3] = ["dependencies", "dev-dependencies", "build-dependencies"];
/// Autres tables d'un module. Tout le reste est refusé : Cargo accepte par exemple
/// `dev_dependencies`, qui échapperait à la liste montrée avant l'accord.
const OTHER_TABLES: [&str; 5] = ["package", "features", "lints", "lib", "target"];
/// Réglages acceptés. Les autres, comme `git` ou `path`, prendraient du code ailleurs.
const SETTINGS: [&str; 5] = [
    "version",
    "features",
    "default-features",
    "optional",
    "package",
];
const FRAMEWORK: [&str; 6] = [
    "imbolo-admin",
    "imbolo-auth",
    "imbolo-data",
    "imbolo-mail",
    "imbolo-runtime",
    "imbolo-template",
];

#[derive(Debug, Default)]
pub(super) struct Crates {
    /// Crates internes au projet, avec leur dossier.
    own: BTreeMap<String, String>,
    /// Contrats d'autres modules, en crates séparées.
    contracts: BTreeSet<String>,
    /// Modules appelés par leur propre crate, comme le permet un monolithe.
    direct: BTreeSet<String>,
    framework: BTreeSet<String>,
    /// Version de chaque crate publiée.
    published: BTreeMap<String, String>,
    /// Déclarations à ajouter au projet, si elles y manquent.
    shared: BTreeMap<String, Item>,
    pub(super) has_interface: bool,
    pub(super) has_build_script: bool,
}

fn parse(text: &str, path: &Path) -> Result<DocumentMut, ScaffoldError> {
    text.parse().map_err(|error: toml_edit::TomlError| {
        refused(format!("{} : {}", path.display(), error.message()))
    })
}

impl Crates {
    pub(super) fn read(
        module: &str,
        others: &[&String],
        files: &BTreeMap<PathBuf, String>,
        workspace: &str,
    ) -> Result<Self, ScaffoldError> {
        let workspace = parse(workspace, Path::new("Cargo.toml"))?;
        let common = workspace
            .get("workspace")
            .and_then(|workspace| workspace.get("dependencies"))
            .and_then(Item::as_table_like)
            .ok_or_else(|| refused("Cargo.toml : table workspace.dependencies absente"))?;
        let mut crates = Self::default();
        let packages = [
            (module.to_owned(), format!("modules/{module}")),
            (format!("{module}-contract"), format!("contracts/{module}")),
        ];
        for (name, directory) in packages {
            let path = Path::new(&directory).join("Cargo.toml");
            let Some(text) = files.get(&path) else {
                continue;
            };
            let document = parse(text, &path)?;
            refuse_unknown_tables(&document, &path)?;
            let package = document.get("package");
            let found = package.and_then(|package| package.get("name"));
            if found.and_then(Item::as_str) != Some(&name) {
                return Err(refused(format!(
                    "{} : le paquet devrait s'appeler {name}",
                    path.display()
                )));
            }
            crates.has_build_script |= files.contains_key(&Path::new(&directory).join("build.rs"))
                || package.is_some_and(|package| package.get("build").is_some());
            crates.own.insert(name, directory);
            for table in tables(&document) {
                for (name, item) in table.iter() {
                    crates.add(name, item, common, others)?;
                }
            }
        }
        if !crates.own.contains_key(module) {
            return Err(refused(format!("modules/{module}/Cargo.toml est absent")));
        }
        Ok(crates)
    }

    fn add(
        &mut self,
        name: &str,
        item: &Item,
        common: &dyn TableLike,
        others: &[&String],
    ) -> Result<(), ScaffoldError> {
        let is_common = item.get("workspace").and_then(Item::as_bool) == Some(true);
        if is_common {
            if name == "interface" {
                self.has_interface = true;
                return Ok(());
            }
            if FRAMEWORK.contains(&name) {
                self.framework.insert(name.to_owned());
                return Ok(());
            }
            if let Some(module) = name.strip_suffix("-contract") {
                self.contracts.insert(module.to_owned());
                return Ok(());
            }
            if others.iter().any(|other| *other == name) {
                self.direct.insert(name.to_owned());
                return Ok(());
            }
        }
        let item = if is_common {
            let found = common.get(name);
            found
                .ok_or_else(|| refused(format!("la version de {name} est absente de Cargo.toml")))?
        } else {
            item
        };
        let (package, version) = published(name, item)?;
        self.published.insert(package, version);
        if is_common {
            self.shared.insert(name.to_owned(), item.clone());
        }
        Ok(())
    }

    pub(super) fn framework(&self) -> impl Iterator<Item = &str> {
        self.framework.iter().map(String::as_str)
    }

    /// Vérifie que le projet range ses contrats là où le module les cherche.
    pub(super) fn check_layout(
        &self,
        root: &Path,
        module: &str,
        has_inner_contract: bool,
        is_monolith: bool,
    ) -> Result<(), ScaffoldError> {
        if !is_monolith && (has_inner_contract || !self.direct.is_empty()) {
            return Err(refused(
                "ce module vient d'un monolithe et garde un contrat dans un module : \
                 faire d'abord évoluer son projet avec fw evolve --to monolithe-modulaire",
            ));
        }
        let others = self.contracts.iter().filter(|name| *name != module);
        let separate = others.map(|name| (name, format!("contracts/{name}/src/lib.rs")));
        let direct = self.direct.iter();
        let direct = direct.map(|name| (name, format!("modules/{name}/src/contract.rs")));
        for (name, path) in separate.chain(direct) {
            if !root.join(&path).is_file() {
                return Err(refused(format!(
                    "ce module cherche le contrat de {name} dans {path}, absent de ce projet"
                )));
            }
        }
        Ok(())
    }

    pub(super) fn published(&self) -> impl Iterator<Item = (&str, &str)> {
        let crates = self.published.iter();
        crates.map(|(name, version)| (name.as_str(), version.as_str()))
    }

    /// Complète les dépendances du projet. Une version déjà choisie par l'équipe est gardée.
    pub(super) fn declare(&self, workspace: &mut Workspace<'_>) -> Result<(), ScaffoldError> {
        for (name, directory) in &self.own {
            workspace.add_dependency(name, directory)?;
        }
        for name in &self.framework {
            workspace.add_framework_dependency(name)?;
        }
        for (name, item) in &self.shared {
            workspace.add_missing_dependency(name, item)?;
        }
        Ok(())
    }
}

/// Une table inconnue pourrait apporter du code sans être montrée.
fn refuse_unknown_tables(document: &DocumentMut, path: &Path) -> Result<(), ScaffoldError> {
    let known = |name: &str| SECTIONS.contains(&name) || OTHER_TABLES.contains(&name);
    let roots = document.iter().filter(|(name, _)| !known(name));
    let targets = document.get("target").and_then(Item::as_table_like);
    let targets = targets.into_iter().flat_map(|targets| targets.iter());
    let targets = targets.filter_map(|(_, item)| item.as_table_like());
    let nested = targets.flat_map(|target| target.iter());
    let nested = nested.filter(|(name, _)| !SECTIONS.contains(name));
    match roots.chain(nested).next() {
        Some((name, _)) => Err(refused(format!(
            "{} : table {} non prise en charge",
            path.display(),
            name.escape_debug()
        ))),
        None => Ok(()),
    }
}

/// Toutes les tables de dépendances, y compris celles réservées à un système.
fn tables(document: &DocumentMut) -> Vec<&dyn TableLike> {
    let targets = document.get("target").and_then(Item::as_table_like);
    let targets = targets.into_iter().flat_map(|targets| targets.iter());
    let targets = targets.filter_map(|(_, item)| item.as_table_like());
    let roots = std::iter::once(document.as_table() as &dyn TableLike).chain(targets);
    roots
        .flat_map(|root| SECTIONS.iter().filter_map(|section| root.get(section)))
        .filter_map(Item::as_table_like)
        .collect()
}

/// Nom et version d'une crate du registre public.
fn published(name: &str, item: &Item) -> Result<(String, String), ScaffoldError> {
    let elsewhere = || refused(format!("{name} ne vient pas du registre de Cargo"));
    let (package, version) = match (item.as_str(), item.as_table_like()) {
        (Some(version), _) => (name, version),
        (None, Some(table)) => {
            if table.iter().any(|(key, _)| !SETTINGS.contains(&key)) {
                return Err(elsewhere());
            }
            let version = table.get("version").and_then(Item::as_str);
            let package = table.get("package").and_then(Item::as_str);
            (package.unwrap_or(name), version.ok_or_else(elsewhere)?)
        }
        (None, None) => return Err(elsewhere()),
    };
    let is_plain = |text: &str| text.chars().all(|c| c.is_ascii_graphic() || c == ' ');
    if is_plain(package) && is_plain(version) {
        Ok((package.to_owned(), version.to_owned()))
    } else {
        Err(refused("nom ou version de crate illisible"))
    }
}
