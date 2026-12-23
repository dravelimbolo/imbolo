//! Règles que la syntaxe TOML ne peut pas exprimer.

use std::collections::{BTreeMap, BTreeSet};

use crate::model::{Content, Module};
use crate::{ManifestError, SCHEMA_VERSION};

pub(crate) fn validate(content: &Content) -> Result<(), ManifestError> {
    if content.schema != SCHEMA_VERSION {
        return Err(ManifestError::UnsupportedSchema(content.schema));
    }
    for (name, module) in &content.modules {
        if !is_valid_name(name) {
            return Err(ManifestError::InvalidName(name.clone()));
        }
        check_dependencies(name, module, &content.modules)?;
        check_events(name, module, content)?;
    }
    check_cycles(&content.modules)
}

fn is_valid_name(name: &str) -> bool {
    name.starts_with(|first: char| first.is_ascii_lowercase())
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

fn check_dependencies(
    name: &str,
    module: &Module,
    modules: &BTreeMap<String, Module>,
) -> Result<(), ManifestError> {
    match module.depends_on.iter().find(|d| !modules.contains_key(*d)) {
        Some(dependency) => Err(ManifestError::UnknownDependency {
            module: name.to_owned(),
            dependency: dependency.clone(),
        }),
        None => Ok(()),
    }
}

/// Écouter un module qu'on appelle est permis : ce n'est pas un cycle de dépendances.
fn check_events(name: &str, module: &Module, content: &Content) -> Result<(), ManifestError> {
    let refuse = |emitter: &String, reason| {
        Err(ManifestError::InvalidListener {
            module: name.to_owned(),
            emitter: emitter.clone(),
            reason,
        })
    };
    for emitter in &module.listens_to {
        let Some(found) = content.modules.get(emitter) else {
            return refuse(emitter, "ce module n'existe pas");
        };
        if emitter == name {
            return refuse(emitter, "un module ne s'écoute pas lui-même");
        }
        if !content.architecture.deployment.allows_events() {
            return refuse(
                emitter,
                "passer d'abord en événementiel : fw evolve --to evenementiel",
            );
        }
        if module.database.is_none() || found.database.is_none() {
            return refuse(
                emitter,
                "les deux modules doivent déclarer une base, où les événements sont écrits avec les données",
            );
        }
    }
    Ok(())
}

fn check_cycles(modules: &BTreeMap<String, Module>) -> Result<(), ManifestError> {
    let mut done = BTreeSet::new();
    for name in modules.keys() {
        visit(name, modules, &mut Vec::new(), &mut done)?;
    }
    Ok(())
}

fn visit<'a>(
    name: &'a str,
    modules: &'a BTreeMap<String, Module>,
    path: &mut Vec<&'a str>,
    done: &mut BTreeSet<&'a str>,
) -> Result<(), ManifestError> {
    if done.contains(name) {
        return Ok(());
    }
    if let Some(start) = path.iter().position(|visited| *visited == name) {
        let cycle = path[start..].iter().chain([&name]);
        return Err(ManifestError::Cycle(
            cycle.map(ToString::to_string).collect(),
        ));
    }
    path.push(name);
    for dependency in &modules[name].depends_on {
        visit(dependency, modules, path, done)?;
    }
    path.pop();
    done.insert(name);
    Ok(())
}
