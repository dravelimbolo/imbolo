//! Simulation d'une extraction sur l'application témoin.

#![allow(clippy::unwrap_used)]

mod common;

use std::fs;
use std::path::Path;
use std::process::Command;

use common::{DISPLAYED_CHOICES, Project, request};
use imbolo_evolve::{Plan, PlanError};
use imbolo_manifest::{Execution, TransactionStrategy};

fn plan(project: &Project, module: &str, transactions: &[&str]) -> Result<Plan, PlanError> {
    Plan::compute(
        project.root(),
        &project.manifest(),
        &request(module, transactions),
    )
}

#[test]
fn annonce_les_effets_sans_rien_ecrire() {
    let project = Project::new();
    let before = project.snapshot();
    let plan = plan(&project, "commandes", &[]).unwrap();
    assert_eq!(project.snapshot(), before);
    let operations: Vec<_> = plan
        .remote_calls
        .iter()
        .map(|c| c.operation.as_str())
        .collect();
    assert_eq!(operations, ["find", "reserve", "release"]);
    assert_eq!(
        plan.undecided()
            .map(|t| t.name.as_str())
            .collect::<Vec<_>>(),
        ["passer_commande"]
    );
    let allowed = |path: &Path| {
        path.starts_with("generated")
            || path.components().count() <= 2
            || path == Path::new(DISPLAYED_CHOICES)
    };
    assert!(plan.files().keys().all(|path| allowed(path)));
    let text = plan.to_string();
    for expected in ["saga", "outbox", "idempotence", "ne sont pas transférées"] {
        assert!(text.contains(expected), "{expected}");
    }
}

#[test]
fn enregistre_la_decision_dans_le_manifeste() {
    let project = Project::new();
    let plan = plan(&project, "commandes", &["passer_commande"]).unwrap();
    assert_eq!(plan.undecided().count(), 0);
    let module = &plan.manifest.modules()["commandes"];
    assert_eq!(module.execution, Execution::Service);
    assert_eq!(
        module.transactions["passer_commande"],
        TransactionStrategy::Saga
    );
}

#[test]
fn refuse_une_demande_incoherente() {
    let project = Project::new();
    assert!(matches!(
        plan(&project, "absent", &[]),
        Err(PlanError::Manifest(_))
    ));
    let useless = plan(&project, "commandes", &["autre"]);
    assert!(matches!(useless, Err(PlanError::UselessDecision(name)) if name == "autre"));
}

#[test]
fn refuse_un_projet_qui_enfreint_ses_regles() {
    let project = Project::new();
    let path = project.root().join("modules/commandes/src/domain/mod.rs");
    fs::write(path, "use axum::Router;").unwrap();
    assert!(matches!(
        plan(&project, "commandes", &[]),
        Err(PlanError::Violations(_))
    ));
}

#[test]
fn refuse_un_cablage_modifie_ou_perime() {
    let project = Project::new();
    project.edit(
        "fw.toml",
        "depend_de = [\"catalogue\"]",
        "depend_de = [\"catalogue\"]\nexecution = \"service\"\ntransactions.passer_commande = \"saga\"\n[modules.autre]",
    );
    fs::create_dir_all(project.root().join("modules/autre/src")).unwrap();
    fs::write(project.root().join("modules/autre/Cargo.toml"), "").unwrap();
    fs::write(
        project.root().join("modules/autre/src/lib.rs"),
        "pub fn build() {}",
    )
    .unwrap();
    assert!(matches!(
        plan(&project, "autre", &[]),
        Err(PlanError::OutdatedWiring)
    ));
    assert!(matches!(
        plan(&project, "commandes", &[]),
        Err(PlanError::AlreadyService(_))
    ));

    let project = Project::new();
    project.edit("generated/wiring/src/lib.rs", "local()", "default()");
    assert!(matches!(
        plan(&project, "commandes", &[]),
        Err(PlanError::Codegen(_))
    ));
}

/// Le code produit doit compiler sans avertissement, dans les deux sens.
#[test]
fn produit_un_cablage_qui_compile() {
    let extracted = |module: &str| {
        let project = Project::new();
        let plan = plan(&project, module, &["passer_commande"]).unwrap();
        fs::write(project.root().join("fw.toml"), plan.manifest.to_string()).unwrap();
        plan.changes.apply(project.root()).unwrap();
        project
    };
    let projects = [
        extracted("commandes"),
        extracted("catalogue"),
        Project::monolith(),
    ];
    for project in projects {
        let output = Command::new("cargo")
            .args(["clippy", "--quiet", "--workspace", "--", "-D", "warnings"])
            .current_dir(project.root())
            .env(
                "CARGO_TARGET_DIR",
                concat!(env!("CARGO_TARGET_TMPDIR"), "/evolution-lint"),
            )
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
}

#[test]
fn n_extrait_pas_un_service_d_un_monolithe() {
    let project = Project::monolith();
    let refused = plan(&project, "commandes", &["passer_commande"]);
    assert!(matches!(refused, Err(PlanError::NeedsContracts)));
}

/// `commandes` a deux transactions : l'extraction d'un troisième module n'en coupe qu'une.
#[test]
fn garde_l_isolation_des_transactions_locales() {
    let project = Project::new();
    let write = |path: &str, text: &str| {
        let path = project.root().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    };
    write(
        "contracts/stock/src/lib.rs",
        "pub trait Stock { async fn count(&self) -> imbolo_runtime::Result<u32>; }",
    );
    write("contracts/stock/Cargo.toml", "");
    write("modules/stock/src/lib.rs", "pub fn build() {}");
    write("modules/stock/Cargo.toml", "");
    write(
        "modules/commandes/src/application/livrer.rs",
        "fn f(t: T) { t.begin_shared(\"livrer\", &[\"stock\"]); }",
    );
    project.edit(
        "fw.toml",
        "depend_de = [\"catalogue\"]",
        "depend_de = [\"catalogue\", \"stock\"]\n\n[modules.stock]",
    );
    project.wire();
    assert!(
        project
            .read("generated/wiring/src/lib.rs")
            .contains("build(transactions.clone()")
    );

    let plan = plan(&project, "stock", &["livrer"]).unwrap();
    let cut: Vec<_> = plan.decisions.iter().map(|d| &d.transaction.name).collect();
    assert_eq!(cut, ["livrer"]);
    plan.changes.apply(project.root()).unwrap();
    let wiring = project.read("generated/wiring/src/lib.rs");
    assert!(
        wiring.contains("transactions.with_sagas(&[\"livrer\"])"),
        "{wiring}"
    );
}
