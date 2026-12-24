//! Passage d'un monolithe à un monolithe modulaire.
//!
//! Le contrat de chaque module quitte celui-ci pour sa propre crate. Seuls les
//! imports et les `Cargo.toml` changent.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use imbolo_manifest::Manifest;

use crate::{PlanError, Sources, cargo, rewrite};

pub(crate) fn sources(root: &Path, target: &Manifest) -> Result<Sources, PlanError> {
    let mut sources = Sources::new(root);
    let modules = target.modules();
    let moved: BTreeSet<String> = modules
        .keys()
        .filter(|name| keeps_contract(root, name))
        .cloned()
        .collect();
    let mut blockers = Vec::new();
    for name in &moved {
        let path = imbolo_codegen::internal_contract_path(name);
        let syntax = rewrite::parse(&path, &sources.read(&path)?)?;
        blockers.extend(rewrite::contract_blockers(&path, &syntax));
    }
    if !blockers.is_empty() {
        return Err(PlanError::Blocked(blockers));
    }

    for name in modules.keys() {
        let directory = Path::new("modules").join(name);
        rewrite_imports(root, &mut sources, &directory, &moved)?;
        cargo::swap(&mut sources, &directory.join("Cargo.toml"), &moved)?;
    }
    // L'application peut continuer à utiliser un module, mais plus son contrat interne.
    let app = Path::new("app");
    for name in rewrite_imports(root, &mut sources, app, &moved)? {
        cargo::depend(&mut sources, &app.join("Cargo.toml"), &name)?;
    }
    for name in &moved {
        separate(root, &mut sources, name)?;
    }
    ensure_allowed(&sources, target)?;
    Ok(sources)
}

fn keeps_contract(root: &Path, module: &str) -> bool {
    let separate = root.join("contracts").join(module).join("Cargo.toml");
    let inside = root.join(imbolo_codegen::internal_contract_path(module));
    inside.is_file() && !separate.is_file()
}

/// Corrige les imports d'une crate et rend les contrats qu'elle utilise.
fn rewrite_imports(
    root: &Path,
    sources: &mut Sources,
    directory: &Path,
    moved: &BTreeSet<String>,
) -> Result<BTreeSet<String>, PlanError> {
    let mut used = BTreeSet::new();
    for path in sources.rust_files(directory)? {
        let before = sources.read(&path)?;
        let syntax = rewrite::parse(&path, &before)?;
        let (after, modules) = rewrite::contract_imports(&syntax, &before, moved);
        if !modules.is_empty() {
            let after = rewrite::keep_format(root, &before, after)?;
            sources.write(&path, after)?;
            used.extend(modules);
        }
    }
    Ok(used)
}

/// Déplace le contrat d'un module dans sa propre crate.
fn separate(root: &Path, sources: &mut Sources, module: &str) -> Result<(), PlanError> {
    let inside = imbolo_codegen::internal_contract_path(module);
    let text = sources.read(&inside)?;
    let used = rewrite::identifiers(&rewrite::parse(&inside, &text)?);
    let manifest = Path::new("modules").join(module).join("Cargo.toml");
    let directory = Path::new("contracts").join(module);
    let cargo = cargo::contract(sources, &manifest, module, &used)?;
    sources.write(&directory.join("Cargo.toml"), cargo)?;
    sources.write(&directory.join("src/lib.rs"), text)?;
    sources.remove(&inside);

    let library = PathBuf::from(format!("modules/{module}/src/lib.rs"));
    let before = sources.read(&library)?;
    let syntax = rewrite::parse(&library, &before)?;
    let after = rewrite::import_own_contract(&library, &syntax, &before, module)?;
    let after = rewrite::keep_format(root, &before, after)?;
    sources.write(&library, after)?;
    cargo::depend(sources, &manifest, module)?;
    cargo::declare(sources, module)
}

/// Applique les règles de l'architecture visée au résultat, avant toute écriture.
pub(crate) fn ensure_allowed(sources: &Sources, target: &Manifest) -> Result<(), PlanError> {
    let preview = sources.preview(&["modules", "contracts"])?;
    let violations = imbolo_arch::check(preview.path(), target)?;
    if violations.is_empty() {
        Ok(())
    } else {
        Err(PlanError::Blocked(violations))
    }
}
