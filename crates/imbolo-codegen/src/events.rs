//! Câblage des événements entre modules.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use imbolo_manifest::Manifest;

use crate::module::{self, Input};
use crate::topology::internal_url_variable;
use crate::{CodegenError, Process};

/// Modules qui écoutent `emitter`.
pub(crate) fn subscribers<'a>(
    manifest: &'a Manifest,
    emitter: &'a str,
) -> impl Iterator<Item = &'a String> {
    let modules = manifest.modules().iter();
    modules
        .filter(move |(_, module)| module.listens_to.iter().any(|name| name == emitter))
        .map(|(name, _)| name)
}

/// Indique si la base du module contient les tables des événements.
pub(crate) fn uses_events(manifest: &Manifest, module: &str) -> bool {
    !manifest.modules()[module].listens_to.is_empty() || is_heard(manifest, module)
}

/// Indique si un autre module écoute celui-ci.
pub(crate) fn is_heard(manifest: &Manifest, module: &str) -> bool {
    subscribers(manifest, module).next().is_some()
}

/// Vérifie que chaque module écouté sait émettre.
pub(crate) fn check(root: &Path, manifest: &Manifest) -> Result<(), CodegenError> {
    for name in manifest
        .modules()
        .keys()
        .filter(|name| is_heard(manifest, name))
    {
        if !module::inputs(root, name)?.contains(&Input::Events) {
            return Err(CodegenError::Unsupported {
                path: PathBuf::from(format!("modules/{name}/src/lib.rs")),
                message:
                    "ce module est écouté : sa fonction build doit recevoir imbolo_data::events::Events"
                        .to_owned(),
            });
        }
    }
    Ok(())
}

/// Expression qui permet à un module d'émettre.
pub(crate) fn emitter(manifest: &Manifest, module: &str) -> String {
    let names: Vec<_> = subscribers(manifest, module)
        .map(|name| format!("{name:?}"))
        .collect();
    format!("Events::new({module:?}, &[{}])", names.join(", "))
}

/// Tâches de livraison d'un processus, et les abonnés dont elles ont besoin.
pub(crate) fn relays(manifest: &Manifest, process: &Process) -> Relays {
    let mut relays = Relays::default();
    for name in &process.modules {
        if !manifest.modules()[name].listens_to.is_empty() {
            let _ = writeln!(
                relays.subscribers,
                "let {name}_subscriber: Arc<dyn Subscriber> = Arc::new({name}.subscriptions);"
            );
        }
        for subscriber in subscribers(manifest, name) {
            let _ = write!(
                relays.tasks,
                "Box::pin(Relay::new({name}_database.clone(), {name:?}, {subscriber:?}, Arc::clone(&{subscriber}_subscriber)).run()),"
            );
        }
    }
    for name in process.remote_subscribers(manifest) {
        let variable = internal_url_variable(&name);
        let _ = writeln!(
            relays.subscribers,
            "let {name}_subscriber = remote::subscriber({name:?}, {variable:?})?;"
        );
    }
    relays
}

/// Code produit par [`relays`].
#[derive(Default)]
pub(crate) struct Relays {
    pub subscribers: String,
    pub tasks: String,
}
