//! Simulation d'une extraction, sans aucune écriture.

use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};

use fw_arch::{AnalysisError, SharedTransaction, Violation};
use fw_codegen::{Action, Changes, CodegenError, Contract, processes};
use fw_manifest::{Deployment, Execution, FILE_NAME, Manifest, ManifestError, TransactionStrategy};

/// Demande du développeur.
#[derive(Debug, Clone)]
pub struct Request {
    /// Module à extraire en service.
    pub module: String,
    /// Stratégie choisie pour chaque transaction, par nom.
    pub decisions: BTreeMap<String, TransactionStrategy>,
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
    /// Un service a besoin de contrats séparés.
    #[error(
        "dans un monolithe, les modules se connaissent directement. Passer d'abord en monolithe-modulaire"
    )]
    NeedsContracts,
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

/// Effets d'une extraction.
#[derive(Debug)]
pub struct Plan {
    /// Module extrait.
    pub module: String,
    /// Manifeste après l'évolution.
    pub manifest: Manifest,
    /// Fichiers générés à écrire.
    pub changes: Changes,
    /// Appels locaux qui deviendront distants.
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
        let mut target = manifest.clone();
        target.set_execution(&request.module, Execution::Service)?;
        if manifest.modules()[&request.module].execution == Execution::Service {
            return Err(PlanError::AlreadyService(request.module.clone()));
        }
        if manifest.architecture().deployment == Deployment::Monolith {
            return Err(PlanError::NeedsContracts);
        }
        ensure_healthy(root, manifest)?;
        target.set_deployment(Deployment::Microservices);

        let decisions = decisions(root, manifest, &target, request)?;
        for decision in &decisions {
            if let Some(strategy) = decision.strategy {
                let SharedTransaction { owner, name, .. } = &decision.transaction;
                target.set_transaction(owner, name, strategy)?;
            }
        }
        Ok(Self {
            module: request.module.clone(),
            changes: Changes::compute(root, fw_codegen::generate(root, &target)?)?,
            remote_calls: remote_calls(root, manifest, &target)?,
            decisions,
            manifest: target,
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
        files.insert(FILE_NAME.into(), Action::Update);
        files.insert(fw_codegen::LEDGER_PATH.into(), Action::Update);
        files.insert("Cargo.lock".into(), Action::Update);
        files
    }
}

pub(crate) fn ensure_healthy(root: &Path, manifest: &Manifest) -> Result<(), PlanError> {
    let violations = fw_arch::check(root, manifest)?;
    if !violations.is_empty() {
        return Err(PlanError::Violations(violations));
    }
    let current = Changes::compute(root, fw_codegen::generate(root, manifest)?)?;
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

fn decisions(
    root: &Path,
    before: &Manifest,
    after: &Manifest,
    request: &Request,
) -> Result<Vec<Decision>, PlanError> {
    let crosses = |manifest: &Manifest, transaction: &SharedTransaction| {
        transaction
            .modules
            .iter()
            .any(|m| separated(manifest, &transaction.owner, m))
    };
    let mut found = Vec::new();
    for transaction in fw_arch::shared_transactions(root, before)? {
        if crosses(after, &transaction) && !crosses(before, &transaction) {
            let strategy = request.decisions.get(&transaction.name).copied();
            found.push(Decision {
                transaction,
                strategy,
            });
        }
    }
    let useless = request
        .decisions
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

impl fmt::Display for Plan {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(
            out,
            "Évolution : extraire « {} » en service séparé\n\nFichiers",
            self.module
        )?;
        for (path, action) in self.files() {
            writeln!(out, "  {action:<10} {}", path.display())?;
        }
        writeln!(
            out,
            "  Le code de app, modules et contracts reste inchangé."
        )?;
        writeln!(out, "\nDonnées")?;
        writeln!(
            out,
            "  Aucune copie. Les données gardées en mémoire ne sont pas transférées."
        )?;
        writeln!(out, "\nRisques")?;
        writeln!(
            out,
            "  Les URL /{0} passent par un relais vers le service.",
            self.module
        )?;
        for RemoteCall {
            caller,
            provider,
            operation,
        } in &self.remote_calls
        {
            writeln!(
                out,
                "  {caller} -> {provider}.{operation} devient un appel réseau."
            )?;
        }
        for decision in &self.decisions {
            write_decision(out, decision)?;
        }
        Ok(())
    }
}

fn write_decision(out: &mut fmt::Formatter<'_>, decision: &Decision) -> fmt::Result {
    let SharedTransaction {
        name,
        owner,
        modules,
        file,
        line,
    } = &decision.transaction;
    writeln!(
        out,
        "\nTransaction coupée : {name} ({}:{line})",
        file.display()
    )?;
    writeln!(out, "  Modules : {owner}, {}", modules.join(", "))?;
    if decision.strategy.is_some() {
        return writeln!(
            out,
            "  Décision : saga, étapes idempotentes annulées par compensation."
        );
    }
    writeln!(out, "  Décision attendue :")?;
    writeln!(
        out,
        "    saga         étapes compensées, avec clés d'idempotence. Disponible."
    )?;
    writeln!(
        out,
        "    outbox       messages enregistrés puis livrés. Prévu au jalon J5."
    )?;
    writeln!(
        out,
        "    idempotence  insuffisante seule : elle ne défait pas une étape réussie."
    )?;
    writeln!(out, "  Choisir avec : --decision {name}=saga")
}
