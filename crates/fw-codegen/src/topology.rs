//! Répartition des modules entre les processus.

use fw_manifest::{Execution, Manifest};

/// Processus déployé séparément.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Process {
    /// Module extrait, ou `None` pour l'application principale.
    pub service: Option<String>,
    /// Modules exécutés ici, chacun après ses dépendances.
    pub modules: Vec<String>,
}

impl Process {
    fn runs(&self, module: &str) -> bool {
        self.modules.iter().any(|name| name == module)
    }

    /// Modules exécutés ailleurs dont ce processus appelle le contrat.
    #[must_use]
    pub fn remote_dependencies(&self, manifest: &Manifest) -> Vec<String> {
        let dependencies = self
            .modules
            .iter()
            .flat_map(|m| &manifest.modules()[m].depends_on);
        let mut remote: Vec<_> = dependencies
            .filter(|name| !self.runs(name))
            .cloned()
            .collect();
        remote.sort();
        remote.dedup();
        remote
    }

    /// Modules de ce processus dont un autre processus appelle le contrat.
    #[must_use]
    pub fn exposed(&self, manifest: &Manifest) -> Vec<String> {
        let used_elsewhere = |name: &&String| {
            let mut modules = manifest.modules().iter();
            modules.any(|(user, module)| !self.runs(user) && module.depends_on.contains(name))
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
