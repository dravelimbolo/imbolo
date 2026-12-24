//! Simulation d'une évolution, sans aucune écriture.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use imbolo_arch::{AnalysisError, SharedTransaction, Violation};
use imbolo_codegen::{Action, Changes, CodegenError, Contract, processes};
use imbolo_manifest::{
    CodeStyle, Deployment, Execution, FILE_NAME, Manifest, ManifestError, TransactionStrategy,
};

use crate::{Sources, hexagonal, modularize};

/// Demande du développeur.
#[derive(Debug, Clone)]
pub enum Request {
    /// Extraire un module d'un monolithe modulaire en service séparé.
    Extract {
        /// Module à extraire.
        module: String,
        /// Stratégie choisie pour chaque transaction, par nom.
        decisions: BTreeMap<String, TransactionStrategy>,
    },
    /// Séparer les contrats des modules d'un monolithe.
    Modularize,
    /// Permettre aux modules de s'écouter.
    EventDriven,
    /// Replacer un service dans l'application.
    Regroup {
        /// Module à replacer.
        module: String,
    },
    /// Passer l'organisation du code du N-tiers à l'hexagonal.
    Hexagonal,
}

impl Request {
    pub(crate) fn branch(&self) -> String {
        match self {
            Self::Extract { module, .. } => format!("evolution/{module}-microservices"),
            Self::Modularize => "evolution/monolithe-modulaire".to_owned(),
            Self::EventDriven => "evolution/evenementiel".to_owned(),
            Self::Regroup { module } => format!("evolution/{module}-regroupement"),
            Self::Hexagonal => "evolution/hexagonal".to_owned(),
        }
    }

    pub(crate) fn title(&self) -> String {
        match self {
            Self::Extract { module, .. } => format!("extraire {module} en service séparé"),
            Self::Modularize => "séparer les contrats des modules".to_owned(),
            Self::EventDriven => "permettre aux modules de s'écouter".to_owned(),
            Self::Regroup { module } => format!("replacer {module} dans l'application"),
            Self::Hexagonal => "passer le code en hexagonal".to_owned(),
        }
    }
}

/// Appel local qui deviendra un appel réseau.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteCall {
    /// Module appelant.
    pub caller: String,
    /// Module appelé.
    pub provider: String,
    /// Opération du contrat.
    pub operation: String,
}

/// Transaction coupée par l'extraction, et la stratégie retenue.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Decision {
    /// Transaction concernée.
    pub transaction: SharedTransaction,
    /// `None` tant que le développeur n'a pas choisi.
    pub strategy: Option<TransactionStrategy>,
}

/// Raison pour laquelle aucun plan n'est possible.
#[derive(Debug, thiserror::Error)]
pub enum PlanError {
    /// Le projet enfreint déjà ses règles.
    #[error("corriger d'abord les règles d'architecture :\n{}", list(.0))]
    Violations(Vec<Violation>),
    /// Le câblage présent ne correspond pas au manifeste.
    #[error("le câblage n'est pas à jour, lancer d'abord : fw generate wiring")]
    OutdatedWiring,
    /// Le module est déjà un service.
    #[error("le module « {0} » est déjà un service séparé")]
    AlreadyService(String),
    /// Le module n'a jamais quitté l'application.
    #[error("le module « {0} » s'exécute déjà dans l'application")]
    NotService(String),
    /// Un service a besoin de contrats séparés.
    #[error(
        "dans un monolithe, les modules se connaissent directement. Passer d'abord en monolithe-modulaire"
    )]
    NeedsContracts,
    /// Seul un monolithe peut être séparé en modules.
    #[error("seul un monolithe peut être séparé en modules, ce projet est en {}", .0.as_str())]
    NotMonolith(Deployment),
    /// L'organisation visée est déjà en place.
    #[error("le code est déjà en {}", .0.as_str())]
    SameCode(CodeStyle),
    /// Seul un monolithe modulaire passe en événementiel.
    #[error(
        "seul un monolithe modulaire passe en événementiel, ce projet est en {}. En microservices, les modules peuvent déjà s'écouter", .0.as_str()
    )]
    NotModular(Deployment),
    /// Code qu'aucune correction sûre ne permet d'adapter.
    #[error("à corriger à la main avant d'évoluer, rien n'a été modifié :\n{}", list(.0))]
    Blocked(Vec<Violation>),
    /// `Cargo.toml` d'une forme inattendue.
    #[error("{} : {message}", path.display())]
    Cargo {
        /// Fichier concerné.
        path: PathBuf,
        /// Détail de l'erreur.
        message: String,
    },
    /// Fichier illisible ou impossible à écrire.
    #[error("{} : {source}", path.display())]
    Io {
        /// Fichier concerné.
        path: PathBuf,
        /// Cause système.
        source: std::io::Error,
    },
    /// Décision sans objet.
    #[error("la transaction « {0} » n'est pas coupée par cette évolution")]
    UselessDecision(String),
    /// Manifeste incompatible avec la demande.
    #[error(transparent)]
    Manifest(#[from] ManifestError),
    /// Analyse du code impossible.
    #[error(transparent)]
    Analysis(#[from] AnalysisError),
    /// Génération impossible.
    #[error(transparent)]
    Codegen(#[from] CodegenError),
}

fn list(violations: &[Violation]) -> String {
    let lines: Vec<_> = violations
        .iter()
        .map(|violation| format!("  {violation}"))
        .collect();
    lines.join("\n")
}

/// Effets d'une évolution.
#[derive(Debug)]
pub struct Plan {
    /// Évolution demandée.
    pub request: Request,
    /// Manifeste après l'évolution.
    pub manifest: Manifest,
    /// Fichiers générés à écrire.
    pub changes: Changes,
    /// Corrections du code écrit à la main.
    pub sources: Sources,
    /// Appels locaux qui deviendront distants, ou l'inverse lors d'un regroupement.
    pub remote_calls: Vec<RemoteCall>,
    /// Transactions coupées.
    pub decisions: Vec<Decision>,
}

impl Plan {
    /// Calcule le plan sans modifier le projet.
    ///
    /// # Errors
    ///
    /// Renvoie une erreur si le projet n'est pas sain ou si la demande est incohérente.
    pub fn compute(root: &Path, manifest: &Manifest, request: &Request) -> Result<Self, PlanError> {
        match request {
            Request::Extract { module, decisions } => {
                Self::extract(root, manifest, module, decisions)
            }
            Request::Modularize => Self::modularize(root, manifest),
            Request::EventDriven => Self::event_driven(root, manifest),
            Request::Regroup { module } => Self::regroup(root, manifest, module),
            Request::Hexagonal => Self::hexagonal(root, manifest),
        }
    }

    fn extract(
        root: &Path,
        manifest: &Manifest,
        module: &str,
        choices: &BTreeMap<String, TransactionStrategy>,
    ) -> Result<Self, PlanError> {
        let mut target = manifest.clone();
        target.set_execution(module, Execution::Service)?;
        if manifest.modules()[module].execution == Execution::Service {
            return Err(PlanError::AlreadyService(module.to_owned()));
        }
        if manifest.architecture().deployment == Deployment::Monolith {
            return Err(PlanError::NeedsContracts);
        }
        ensure_healthy(root, manifest)?;
        target.set_deployment(Deployment::Microservices);

        let decisions = decisions(root, manifest, &target, choices)?;
        for decision in &decisions {
            if let Some(strategy) = decision.strategy {
                let SharedTransaction { owner, name, .. } = &decision.transaction;
                target.set_transaction(owner, name, strategy)?;
            }
        }
        Ok(Self {
            request: Request::Extract {
                module: module.to_owned(),
                decisions: choices.clone(),
            },
            changes: Changes::compute(root, imbolo_codegen::generate(root, &target)?)?,
            sources: Sources::new(root),
            remote_calls: remote_calls(root, manifest, &target)?,
            decisions,
            manifest: target,
        })
    }

    fn modularize(root: &Path, manifest: &Manifest) -> Result<Self, PlanError> {
        let deployment = manifest.architecture().deployment;
        if deployment != Deployment::Monolith {
            return Err(PlanError::NotMonolith(deployment));
        }
        ensure_healthy(root, manifest)?;
        let mut target = manifest.clone();
        target.set_deployment(Deployment::ModularMonolith);
        let sources = modularize::sources(root, &target)?;
        let generated = imbolo_codegen::generate(root, &target)?;
        Self::rewrite(root, Request::Modularize, target, sources, generated)
    }

    fn event_driven(root: &Path, manifest: &Manifest) -> Result<Self, PlanError> {
        let deployment = manifest.architecture().deployment;
        if deployment != Deployment::ModularMonolith {
            return Err(PlanError::NotModular(deployment));
        }
        ensure_healthy(root, manifest)?;
        let mut target = manifest.clone();
        target.set_deployment(Deployment::EventDriven);
        let generated = imbolo_codegen::generate(root, &target)?;
        let sources = Sources::new(root);
        Self::rewrite(root, Request::EventDriven, target, sources, generated)
    }

    fn regroup(root: &Path, manifest: &Manifest, module: &str) -> Result<Self, PlanError> {
        let mut target = manifest.clone();
        target.set_execution(module, Execution::Local)?;
        if manifest.modules()[module].execution == Execution::Local {
            return Err(PlanError::NotService(module.to_owned()));
        }
        ensure_healthy(root, manifest)?;
        let mut modules = target.modules().values();
        if modules.all(|module| module.execution == Execution::Local) {
            let mut modules = target.modules().values();
            let has_events = modules.any(|module| !module.listens_to.is_empty());
            target.set_deployment(if has_events {
                Deployment::EventDriven
            } else {
                Deployment::ModularMonolith
            });
        }
        for transaction in imbolo_arch::shared_transactions(root, manifest)? {
            if !crosses(&target, &transaction) {
                target.clear_transaction(&transaction.owner, &transaction.name)?;
            }
        }
        let request = Request::Regroup {
            module: module.to_owned(),
        };
        let local_calls = remote_calls(root, &target, manifest)?;
        let generated = imbolo_codegen::generate(root, &target)?;
        let mut plan = Self::rewrite(root, request, target, Sources::new(root), generated)?;
        plan.remote_calls = local_calls;
        Ok(plan)
    }

    fn hexagonal(root: &Path, manifest: &Manifest) -> Result<Self, PlanError> {
        let code = manifest.architecture().code;
        if code != CodeStyle::NTiers {
            return Err(PlanError::SameCode(code));
        }
        ensure_healthy(root, manifest)?;
        let mut target = manifest.clone();
        target.set_code(CodeStyle::Hexagonal);
        let generated = imbolo_codegen::generate(root, &target)?;
        let sources = hexagonal::sources(root, &target, &generated)?;
        Self::rewrite(root, Request::Hexagonal, target, sources, generated)
    }

    /// Plan qui corrige le code sans changer les processus.
    fn rewrite(
        root: &Path,
        request: Request,
        manifest: Manifest,
        sources: Sources,
        generated: BTreeMap<PathBuf, String>,
    ) -> Result<Self, PlanError> {
        Ok(Self {
            request,
            changes: Changes::compute(root, generated)?,
            sources,
            remote_calls: Vec::new(),
            decisions: Vec::new(),
            manifest,
        })
    }

    /// Transactions qui attendent encore un choix.
    pub fn undecided(&self) -> impl Iterator<Item = &SharedTransaction> {
        self.decisions
            .iter()
            .filter(|d| d.strategy.is_none())
            .map(|d| &d.transaction)
    }

    /// Tous les fichiers touchés, manifeste compris.
    #[must_use]
    pub fn files(&self) -> BTreeMap<PathBuf, Action> {
        let mut files = self.changes.actions().clone();
        files.extend(self.sources.actions());
        files.insert(FILE_NAME.into(), Action::Update);
        files.insert(imbolo_codegen::LEDGER_PATH.into(), Action::Update);
        files.insert("Cargo.lock".into(), Action::Update);
        files
    }
}

pub(crate) fn ensure_healthy(root: &Path, manifest: &Manifest) -> Result<(), PlanError> {
    let violations = imbolo_arch::check(root, manifest)?;
    if !violations.is_empty() {
        return Err(PlanError::Violations(violations));
    }
    let current = Changes::compute(root, imbolo_codegen::generate(root, manifest)?)?;
    if current.actions().is_empty() {
        Ok(())
    } else {
        Err(PlanError::OutdatedWiring)
    }
}

/// Indique si deux modules s'exécutent dans des processus différents.
fn separated(manifest: &Manifest, first: &str, second: &str) -> bool {
    let processes = processes(manifest);
    let find = |name: &str| {
        processes
            .iter()
            .position(|p| p.modules.iter().any(|m| m == name))
    };
    find(first) != find(second)
}

/// Indique si une transaction touche plusieurs processus.
fn crosses(manifest: &Manifest, transaction: &SharedTransaction) -> bool {
    let mut modules = transaction.modules.iter();
    modules.any(|module| separated(manifest, &transaction.owner, module))
}

fn decisions(
    root: &Path,
    before: &Manifest,
    after: &Manifest,
    choices: &BTreeMap<String, TransactionStrategy>,
) -> Result<Vec<Decision>, PlanError> {
    let mut found = Vec::new();
    for transaction in imbolo_arch::shared_transactions(root, before)? {
        if crosses(after, &transaction) && !crosses(before, &transaction) {
            let strategy = choices.get(&transaction.name).copied();
            found.push(Decision {
                transaction,
                strategy,
            });
        }
    }
    let useless = choices
        .keys()
        .find(|name| !found.iter().any(|d| d.transaction.name == **name));
    match useless {
        Some(name) => Err(PlanError::UselessDecision(name.clone())),
        None => Ok(found),
    }
}

fn remote_calls(
    root: &Path,
    before: &Manifest,
    after: &Manifest,
) -> Result<Vec<RemoteCall>, PlanError> {
    let mut calls = Vec::new();
    for (caller, module) in after.modules() {
        for provider in &module.depends_on {
            if separated(after, caller, provider) && !separated(before, caller, provider) {
                let operations = Contract::load(root, provider)?.operations.into_iter();
                calls.extend(operations.map(|operation| RemoteCall {
                    caller: caller.clone(),
                    provider: provider.clone(),
                    operation: operation.name,
                }));
            }
        }
    }
    Ok(calls)
}
