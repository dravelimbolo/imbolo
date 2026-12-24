//! Retour d'un service dans l'application.

#![allow(clippy::unwrap_used)]

mod common;

use std::path::Path;

use common::{Build, DISPLAYED_CHOICES, Project, request};
use imbolo_evolve::{Plan, PlanError, Request};
use imbolo_manifest::Deployment;

fn regroup(module: &str) -> Request {
    Request::Regroup {
        module: module.to_owned(),
    }
}

fn apply(project: &Project, request: &Request) {
    let _build = Build::reserve(project);
    let manifest = project.manifest();
    let applied = imbolo_evolve::apply(project.root(), &manifest, request, &mut |_| {}).unwrap();
    project.git(&["merge", "--quiet", "--ff-only", &applied.branch]);
    project.git(&["branch", "--quiet", "--delete", &applied.branch]);
}

#[test]
fn replace_un_service_dans_l_application() {
    let project = Project::with_git();
    let tree = project.git(&["rev-parse", "HEAD^{tree}"]);
    apply(&project, &request("commandes", &["passer_commande"]));
    let manifest = project.manifest();
    assert_eq!(
        manifest.architecture().deployment,
        Deployment::Microservices
    );

    let plan = Plan::compute(project.root(), &manifest, &regroup("commandes")).unwrap();
    let text = plan.to_string();
    for expected in [
        "commandes -> catalogue.reserve redevient un appel local",
        "en mémoire par le service sont perdues",
    ] {
        assert!(text.contains(expected), "{text}");
    }
    apply(&project, &regroup("commandes"));
    assert_eq!(project.git(&["rev-parse", "HEAD^{tree}"]), tree);
    project.assert_untouched();
}

#[test]
fn ne_replace_qu_un_service() {
    let project = Project::new();
    let plan = |module| Plan::compute(project.root(), &project.manifest(), &regroup(module));
    assert!(matches!(plan("commandes"), Err(PlanError::NotService(_))));
    assert!(matches!(plan("absent"), Err(PlanError::Manifest(_))));
}

#[test]
fn garde_les_autres_services() {
    let project = Project::new();
    for module in ["commandes", "catalogue"] {
        let request = request(
            module,
            if module == "commandes" {
                &["passer_commande"]
            } else {
                &[]
            },
        );
        let plan = Plan::compute(project.root(), &project.manifest(), &request).unwrap();
        std::fs::write(project.root().join("fw.toml"), plan.manifest.to_string()).unwrap();
        plan.changes.apply(project.root()).unwrap();
    }
    let plan = Plan::compute(project.root(), &project.manifest(), &regroup("commandes")).unwrap();
    assert_eq!(
        plan.manifest.architecture().deployment,
        Deployment::Microservices
    );
    // La transaction touche toujours un autre processus : sa stratégie reste.
    assert!(!plan.manifest.modules()["commandes"].transactions.is_empty());
}

#[test]
fn passe_en_evenementiel_sans_toucher_au_code() {
    let project = Project::new();
    let plan = |manifest| Plan::compute(project.root(), manifest, &Request::EventDriven);
    let modular = project.manifest();
    let found = plan(&modular).unwrap();
    assert_eq!(
        found.manifest.architecture().deployment,
        Deployment::EventDriven
    );
    assert!(found.sources.actions().is_empty());
    let changed: Vec<_> = found.changes.actions().keys().collect();
    assert_eq!(changed, [Path::new(DISPLAYED_CHOICES)]);
    assert!(
        found
            .to_string()
            .contains("commandes -> catalogue reste un appel direct")
    );
    assert!(matches!(
        plan(&found.manifest),
        Err(PlanError::NotModular(_))
    ));
}
