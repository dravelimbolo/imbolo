//! Lecture de la fonction `build` d'un module.

use std::path::{Path, PathBuf};

use imbolo_manifest::{CodeStyle, Layout, Manifest};
use quote::ToTokens;
use syn::{FnArg, Item, Visibility};

use crate::{CodegenError, contract, events};

/// Valeur attendue par `build`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Input {
    Transactions,
    /// Émission d'événements.
    Events,
    /// Connexion à la base du module.
    Database,
    /// Envoi de messages électroniques.
    Mailer,
    /// Trait du contrat d'un autre module.
    Contract(String),
}

/// Lit les paramètres de `build` dans `modules/<module>/src/lib.rs`.
pub(crate) fn inputs(root: &Path, module: &str) -> Result<Vec<Input>, CodegenError> {
    let path = PathBuf::from(format!("modules/{module}/src/lib.rs"));
    let syntax = contract::parse(root, &path)?;
    let unsupported = |message: &str| CodegenError::Unsupported {
        path: path.clone(),
        message: message.to_owned(),
    };
    let build = syntax.items.iter().find_map(|item| match item {
        Item::Fn(function) if function.sig.ident == "build" => Some(function),
        _ => None,
    });
    let build = build
        .filter(|f| matches!(f.vis, Visibility::Public(_)) && f.sig.asyncness.is_none())
        .ok_or_else(|| unsupported("une fonction publique et synchrone build est attendue"))?;
    let inputs = build.sig.inputs.iter().map(input).collect::<Option<_>>();
    inputs.ok_or_else(|| {
        unsupported(
            "build accepte seulement Transactions, Events, DatabaseConnection, Database, Mailer et Arc<dyn Contrat>",
        )
    })
}

fn input(argument: &FnArg) -> Option<Input> {
    let FnArg::Typed(argument) = argument else {
        return None;
    };
    let text: String = argument.ty.to_token_stream().to_string();
    let words: Vec<_> = text.split_whitespace().collect();
    match words.as_slice() {
        [.., "Events"] => Some(Input::Events),
        [.., "Transactions"] => Some(Input::Transactions),
        [.., "DatabaseConnection" | "Database"] => Some(Input::Database),
        [.., "Mailer"] => Some(Input::Mailer),
        [.., name, ">"] if text.contains("Arc < dyn ") => Some(Input::Contract((*name).to_owned())),
        _ => None,
    }
}

/// Fichier d'une couche, à sa place ou là où une évolution va le prendre.
///
/// Le câblage d'une nouvelle organisation est calculé avant le déplacement des fichiers.
pub(crate) fn layer_file(
    root: &Path,
    module: &str,
    style: CodeStyle,
    layer: fn(Layout) -> &'static str,
    file: &str,
) -> Option<PathBuf> {
    let others = CodeStyle::ALL.into_iter().filter(|other| *other != style);
    let mut paths = [style].into_iter().chain(others).map(|style| {
        let directory = layer(style.layout());
        PathBuf::from(format!("modules/{module}/src/{directory}/{file}.rs"))
    });
    paths.find(|path| root.join(path).is_file())
}

/// Indique si le stockage d'une ressource émet des événements.
///
/// Un fichier absent, pas encore créé, n'en émet pas.
pub fn repository_emits(
    root: &Path,
    module: &str,
    style: CodeStyle,
    resource: &str,
) -> Result<bool, CodegenError> {
    let Some(path) = layer_file(root, module, style, |layout| layout.storage, resource) else {
        return Ok(false);
    };
    let syntax = contract::parse(root, &path)?;
    Ok(syntax.items.iter().any(|item| match item {
        Item::Fn(function) if function.sig.ident == "repository" => {
            let mut inputs = function.sig.inputs.iter();
            inputs.any(|argument| input(argument) == Some(Input::Events))
        }
        _ => false,
    }))
}

/// Indique si la structure `Module` a un champ public `tasks`.
pub(crate) fn has_tasks(root: &Path, module: &str) -> Result<bool, CodegenError> {
    let path = PathBuf::from(format!("modules/{module}/src/lib.rs"));
    let syntax = contract::parse(root, &path)?;
    Ok(syntax.items.iter().any(|item| match item {
        Item::Struct(content) if content.ident == "Module" => content.fields.iter().any(|field| {
            let is_named = field.ident.as_ref().is_some_and(|name| name == "tasks");
            is_named && matches!(field.vis, Visibility::Public(_))
        }),
        _ => false,
    }))
}

/// Indique si le `Cargo.toml` d'un module demande cette crate.
pub(crate) fn depends_on(root: &Path, module: &str, name: &str) -> Result<bool, CodegenError> {
    let path = PathBuf::from(format!("modules/{module}/Cargo.toml"));
    // Un module écrit à la main peut ranger ses dépendances ailleurs : il n'a pas cette commande.
    let content = crate::ledger::read(root, &path)?.unwrap_or_default();
    let text = String::from_utf8_lossy(&content);
    let mut lines = text.lines().map(str::trim_start);
    Ok(lines.any(|line| {
        let rest = line.strip_prefix(name);
        rest.is_some_and(|rest| rest.starts_with(['.', ' ', '=']))
    }))
}

/// Lit les paramètres de la fonction `create` dans `modules/<module>/src/demo.rs`.
///
/// Rend `None` si le module n'a pas d'exemples.
pub(crate) fn demo(root: &Path, module: &str) -> Result<Option<Vec<Input>>, CodegenError> {
    let path = PathBuf::from(format!("modules/{module}/src/demo.rs"));
    if !root.join(&path).is_file() {
        return Ok(None);
    }
    let syntax = contract::parse(root, &path)?;
    let create = syntax.items.iter().find_map(|item| match item {
        Item::Fn(function) if function.sig.ident == "create" => Some(function),
        _ => None,
    });
    let inputs = create
        .filter(|f| matches!(f.vis, Visibility::Public(_)) && f.sig.asyncness.is_some())
        .and_then(|f| f.sig.inputs.iter().map(input).collect::<Option<Vec<_>>>())
        .filter(|inputs| {
            let mut inputs = inputs.iter();
            inputs.all(|input| matches!(input, Input::Database | Input::Events))
        });
    let inputs = inputs.ok_or_else(|| CodegenError::Unsupported {
        path,
        message: "une fonction publique et asynchrone create est attendue, avec seulement DatabaseConnection et Events".to_owned(),
    })?;
    Ok(Some(inputs))
}

/// Modules qui déclarent des migrations.
pub(crate) fn with_migrations(
    root: &Path,
    manifest: &Manifest,
) -> Result<Vec<String>, CodegenError> {
    let mut modules = Vec::new();
    for name in manifest.modules().keys() {
        let has_tables = events::uses_events(manifest, name) || has_tasks(root, name)?;
        if has_tables || has_migrations(root, name)? {
            modules.push(name.clone());
        }
    }
    Ok(modules)
}

/// Indique si le module déclare une fonction publique `migrations`.
pub(crate) fn has_migrations(root: &Path, module: &str) -> Result<bool, CodegenError> {
    let path = PathBuf::from(format!("modules/{module}/src/lib.rs"));
    let syntax = contract::parse(root, &path)?;
    Ok(syntax.items.iter().any(|item| match item {
        Item::Fn(function) => {
            function.sig.ident == "migrations" && matches!(function.vis, Visibility::Public(_))
        }
        _ => false,
    }))
}
