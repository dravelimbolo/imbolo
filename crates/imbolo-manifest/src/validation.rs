//! Règles que la syntaxe TOML ne peut pas exprimer.

use std::collections::{BTreeMap, BTreeSet};

use crate::model::{Content, Database, Execution, InterfaceKind, Module, TemplateSyntax};
use crate::{ManifestError, SCHEMA_VERSION};

/// Processus déjà présents dans un déploiement. Un service du même nom prendrait leur place.
const RESERVED_SERVICES: [&str; 8] = [
    "application",
    "autorite",
    "certificats",
    "frontal",
    "migrations",
    "mongodb",
    "mysql",
    "postgres",
];

/// Modules fournis par Imbolo, dont les tables sont en SQL.
const SQL_MODULES: [&str; 2] = ["auth", "notifications"];

/// Premiers mots d'adresse que l'application sert elle-même.
const RESERVED_ADDRESSES: [&str; 6] = ["api", "app", "docs", "documentation", "health", "sante"];

pub(crate) fn check_service_name(name: &str, execution: Execution) -> Result<(), ManifestError> {
    if execution == Execution::Service && RESERVED_SERVICES.contains(&name) {
        return Err(ManifestError::ReservedService(name.to_owned()));
    }
    Ok(())
}

pub(crate) fn validate(content: &Content) -> Result<(), ManifestError> {
    if content.schema != SCHEMA_VERSION {
        return Err(ManifestError::UnsupportedSchema(content.schema));
    }
    check_interfaces(content)?;
    check_languages(&content.languages)?;
    let is_documents = |database: Option<Database>| database.is_some_and(|d| !d.is_relational());
    if is_documents(content.defaults.database) {
        return Err(ManifestError::DocumentsByDefault);
    }
    for (name, module) in &content.modules {
        if is_documents(module.database) && SQL_MODULES.contains(&name.as_str()) {
            return Err(ManifestError::DocumentsRefused(name.clone()));
        }
        if !is_valid_name(name) {
            return Err(ManifestError::InvalidName(name.escape_debug().to_string()));
        }
        if RESERVED_ADDRESSES.contains(&name.as_str()) {
            return Err(ManifestError::ReservedAddress(name.clone()));
        }
        // Ces noms servent à construire des chemins.
        if !module.resources.iter().all(|name| is_valid_name(name)) {
            return Err(ManifestError::InvalidName(format!("{name}.resources")));
        }
        check_service_name(name, module.execution)?;
        check_dependencies(name, module, &content.modules)?;
        check_events(name, module, content)?;
    }
    check_cycles(&content.modules)
}

/// Un code sert de nom de fichier et passe dans un en-tête : `fr` ou `pt-BR`.
fn check_languages(languages: &[String]) -> Result<(), ManifestError> {
    let is_code = |code: &str| {
        let (language, region) = code.split_once('-').unwrap_or((code, "FR"));
        language.len() == 2
            && region.len() == 2
            && language.chars().all(|c| c.is_ascii_lowercase())
            && region.chars().all(|c| c.is_ascii_uppercase())
    };
    for (index, code) in languages.iter().enumerate() {
        if !is_code(code) || languages[..index].contains(code) {
            return Err(ManifestError::InvalidLanguage(
                code.escape_debug().to_string(),
            ));
        }
    }
    Ok(())
}

fn check_interfaces(content: &Content) -> Result<(), ManifestError> {
    let Some(interface) = &content.interface else {
        return Ok(());
    };
    let clients = &interface.clients;
    let is_repeated = |index: usize| clients[..index].contains(&clients[index]);
    if clients.is_empty() || (0..clients.len()).any(is_repeated) {
        return Err(ManifestError::InvalidInterfaces);
    }
    if clients.iter().filter(|kind| kind.is_client()).count() > 1 {
        return Err(ManifestError::SeveralClients);
    }
    let has_pages = clients.contains(&InterfaceKind::Server);
    if interface.syntax != TemplateSyntax::default() && !has_pages {
        return Err(ManifestError::SyntaxWithoutPages);
    }
    if let Some(zone) = &interface.zone {
        if !has_pages {
            return Err(ManifestError::ZoneWithoutPages);
        }
        // Le nom exact est exigé : il est recopié dans le code du projet.
        let found = jiff::tz::TimeZone::get(zone).ok();
        if found.is_none_or(|found| found.iana_name() != Some(zone)) {
            return Err(ManifestError::UnknownZone(zone.escape_debug().to_string()));
        }
    }
    Ok(())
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
        let is_sql = |module: &Module| module.database.is_some_and(Database::is_relational);
        if !is_sql(module) || !is_sql(found) {
            return refuse(
                emitter,
                "les deux modules doivent déclarer une base SQL, où les événements sont écrits avec les données",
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
