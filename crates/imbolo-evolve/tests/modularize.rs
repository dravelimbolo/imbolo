//! Passage réel d'un monolithe au monolithe modulaire.

#![allow(clippy::unwrap_used)]

mod common;

use common::{Build, Project};
use imbolo_evolve::{Plan, PlanError, Request};

fn plan(project: &Project) -> Result<Plan, PlanError> {
    Plan::compute(project.root(), &project.manifest(), &Request::Modularize)
}

/// Lignes signalées par un refus, qui ne doit rien avoir écrit.
fn blocked(project: &Project) -> Vec<String> {
    let before = project.snapshot();
    let result = plan(project);
    assert_eq!(project.snapshot(), before);
    match result {
        Err(PlanError::Blocked(violations)) => violations.iter().map(ToString::to_string).collect(),
        other => panic!("refus attendu : {other:?}"),
    }
}

#[test]
fn separe_les_contrats_puis_revient_en_arriere() {
    let project = Project::monolith().versioned();
    let tree = project.git(&["rev-parse", "HEAD^{tree}"]);
    let build = Build::reserve(&project);
    let manifest = project.manifest();
    let request = Request::Modularize;
    let applied = imbolo_evolve::apply(project.root(), &manifest, &request, &mut |_| {}).unwrap();
    assert_eq!(applied.branch, "evolution/monolithe-modulaire");
    project.git(&["merge", "--quiet", "--ff-only", &applied.branch]);

    // Le résultat est celui qu'un développeur a écrit à la main.
    let expected = Project::new();
    for path in [
        "contracts/catalogue/src/lib.rs",
        "contracts/catalogue/Cargo.toml",
        "modules/catalogue/Cargo.toml",
        "modules/commandes/Cargo.toml",
        "modules/commandes/src/lib.rs",
        "modules/commandes/src/application/mod.rs",
        "Cargo.toml",
        "fw.toml",
    ] {
        assert_eq!(project.read(path), expected.read(path), "{path}");
    }
    let changes = project.git(&[
        "diff",
        "--unified=0",
        "main~1",
        "main",
        "--",
        "modules/catalogue/src",
    ]);
    let added: Vec<_> = changes
        .lines()
        .filter(|line| line.starts_with('+') && !line.starts_with("+++"))
        .collect();
    assert_eq!(added, ["+use catalogue_contract as contract;"]);

    project.git(&["branch", "--quiet", "--delete", &applied.branch]);
    imbolo_evolve::rollback(project.root(), &mut |_| {}).unwrap();
    drop(build);
    assert_eq!(project.git(&["rev-parse", "HEAD^{tree}"]), tree);
    project.assert_untouched();
}

#[test]
fn refuse_un_usage_direct_impossible_a_convertir() {
    let project = Project::monolith();
    let file = "modules/commandes/src/adapters/http.rs";
    let text = project.read(file);
    let line = text.lines().count() + 1;
    let direct = "fn direct(_: catalogue::contract::Product) { let _ = catalogue::build; }\n";
    std::fs::write(project.root().join(file), format!("{text}{direct}")).unwrap();
    let found = blocked(&project);
    assert!(
        found[0].starts_with(&format!("{file}:{line} ")),
        "{found:?}"
    );
    assert!(found[0].contains("catalogue-contract"), "{found:?}");
}

#[test]
fn refuse_un_contrat_lie_a_son_module() {
    let project = Project::monolith();
    let file = "modules/catalogue/src/contract.rs";
    let text = project.read(file);
    let line = text.lines().count() + 1;
    let linked = "pub(crate) type Stock = crate::domain::StockedProduct;\n";
    std::fs::write(project.root().join(file), format!("{text}{linked}")).unwrap();
    let found = blocked(&project);
    assert_eq!(found.len(), 2, "{found:?}");
    let place = format!("{file}:{line} ");
    assert!(
        found.iter().all(|text| text.starts_with(&place)),
        "{found:?}"
    );
}

#[test]
fn convertit_chaque_forme_d_import() {
    let project = Project::monolith();
    let file = "modules/commandes/src/adapters/forms.rs";
    let text = "//! Formes d'import.\n\nuse catalogue::contract; // note\nuse catalogue::contract as autre;\nuse catalogue::contract::*;\nuse catalogue::contract::{Catalogue, Product};\n";
    std::fs::write(project.root().join(file), text).unwrap();
    let plan = plan(&project).unwrap();
    plan.sources.apply(project.root()).unwrap();
    let expected = text
        .replace("catalogue::contract;", "catalogue_contract as contract;")
        .replace("catalogue::contract", "catalogue_contract");
    let sorted = |text: &str| {
        let mut lines: Vec<_> = text.lines().map(ToOwned::to_owned).collect();
        lines.sort();
        lines
    };
    assert_eq!(sorted(&project.read(file)), sorted(&expected));
}

#[test]
fn n_accepte_qu_un_monolithe() {
    let refused = plan(&Project::new());
    assert!(matches!(refused, Err(PlanError::NotMonolith(_))));
}
