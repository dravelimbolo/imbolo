//! Répartition des modules entre les processus.

use std::collections::BTreeSet;

use imbolo_manifest::{Execution, Manifest};

/// Nom de l'application principale parmi les processus.
pub const APPLICATION: &str = "application";
/// Module qui vérifie l'identité, appelé par tous les processus.
pub const IDENTITY_MODULE: &str = "auth";

/// Modules dont `module` appelle le contrat, identité comprise.
fn needs<'a>(module: &str, manifest: &'a Manifest) -> impl Iterator<Item = &'a String> {
    let identity = manifest
        .modules()
        .keys()
        .find(|name| *name == IDENTITY_MODULE);
    let identity = identity.filter(|_| module != IDENTITY_MODULE);
    manifest.modules()[module].depends_on.iter().chain(identity)
}

/// Processus déployé séparément.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Process {
    /// Module extrait, ou `None` pour l'application principale.
    pub service: Option<String>,
    /// Modules exécutés ici, chacun après ses dépendances.
    pub modules: Vec<String>,
}

impl Process {
    /// Nom du processus, qui est aussi son identité dans son certificat.
    #[must_use]
    pub fn name(&self) -> &str {
        self.service.as_deref().unwrap_or(APPLICATION)
    }

    fn runs(&self, module: &str) -> bool {
        self.modules.iter().any(|name| name == module)
    }

    /// Modules exécutés ailleurs dont ce processus appelle le contrat.
    #[must_use]
    pub fn remote_dependencies(&self, manifest: &Manifest) -> Vec<String> {
        let dependencies = self.modules.iter().flat_map(|m| needs(m, manifest));
        let mut remote: Vec<_> = dependencies
            .filter(|name| !self.runs(name))
            .cloned()
            .collect();
        remote.sort();
        remote.dedup();
        remote
    }

    /// Modules exécutés ailleurs qui écoutent un module de ce processus.
    #[must_use]
    pub fn remote_subscribers(&self, manifest: &Manifest) -> Vec<String> {
        let modules = manifest.modules().iter();
        modules
            .filter(|(name, _)| !self.runs(name))
            .filter(|(_, module)| module.listens_to.iter().any(|emitter| self.runs(emitter)))
            .map(|(name, _)| name.clone())
            .collect()
    }

    /// Modules de ce processus qui écoutent un module exécuté ailleurs.
    #[must_use]
    pub fn receivers(&self, manifest: &Manifest) -> Vec<String> {
        let listens_elsewhere = |name: &&String| {
            let mut emitters = manifest.modules()[*name].listens_to.iter();
            emitters.any(|emitter| !self.runs(emitter))
        };
        let modules = self.modules.iter();
        modules.filter(listens_elsewhere).cloned().collect()
    }

    /// Modules dont ce processus doit connaître l'adresse interne.
    #[must_use]
    pub fn reached(&self, manifest: &Manifest) -> BTreeSet<String> {
        let mut modules = self.remote_dependencies(manifest);
        modules.extend(self.remote_subscribers(manifest));
        modules.into_iter().collect()
    }

    /// Processus qui appellent un module de celui-ci ou lui livrent des événements.
    #[must_use]
    pub fn callers(&self, manifest: &Manifest) -> Vec<String> {
        let reaches = |other: &Process| {
            let reached = other.reached(manifest);
            self.modules.iter().any(|name| reached.contains(name))
        };
        let others = processes(manifest).into_iter();
        others
            .filter(reaches)
            .map(|other| other.name().to_owned())
            .collect()
    }

    /// Modules de ce processus dont un autre processus appelle le contrat.
    #[must_use]
    pub fn exposed(&self, manifest: &Manifest) -> Vec<String> {
        let used_elsewhere = |name: &&String| {
            let mut users = manifest.modules().keys().filter(|user| !self.runs(user));
            users.any(|user| needs(user, manifest).any(|needed| needed == *name))
        };
        self.modules
            .iter()
            .filter(used_elsewhere)
            .cloned()
            .collect()
    }
}

/// Liste les processus, l'application principale en premier.
#[must_use]
pub fn processes(manifest: &Manifest) -> Vec<Process> {
    let mut ordered = Vec::new();
    for name in manifest.modules().keys() {
        visit(name, manifest, &mut ordered);
    }
    let is_service = |name: &String| manifest.modules()[name].execution == Execution::Service;
    let (services, local): (Vec<_>, Vec<_>) = ordered.into_iter().partition(is_service);
    let services = services.into_iter().map(|name| Process {
        service: Some(name.clone()),
        modules: vec![name],
    });
    std::iter::once(Process {
        service: None,
        modules: local,
    })
    .chain(services)
    .collect()
}

fn visit(name: &str, manifest: &Manifest, ordered: &mut Vec<String>) {
    if ordered.iter().any(|done| done == name) {
        return;
    }
    for dependency in &manifest.modules()[name].depends_on {
        visit(dependency, manifest, ordered);
    }
    ordered.push(name.to_owned());
}

/// Variable donnant l'adresse de la base d'un module.
#[must_use]
pub fn database_url_variable(module: &str) -> String {
    format!("FW_{}_DATABASE_URL", module.to_uppercase())
}

/// Variable donnant l'adresse publique d'un service, lue par le relais.
#[must_use]
pub fn public_url_variable(module: &str) -> String {
    format!("FW_{}_URL", module.to_uppercase())
}

/// Variable donnant l'adresse interne du processus qui exécute un module.
#[must_use]
pub fn internal_url_variable(module: &str) -> String {
    format!("FW_{}_INTERNAL_URL", module.to_uppercase())
}
