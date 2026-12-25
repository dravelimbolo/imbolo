//! Règles appliquées à de petits projets écrits dans un dossier temporaire.

#![allow(clippy::unwrap_used)]

use std::fs;
use std::path::{Path, PathBuf};

use imbolo_arch::{AnalysisError, check, shared_transactions};
use imbolo_manifest::Manifest;
use tempfile::TempDir;

const MANIFEST: &str = "[architecture]\ncode = \"hexagonal\"\ndeploiement = \"monolithe-modulaire\"\n[modules.a]\ndepend_de = [\"b\"]\n[modules.b]\n[modules.c]\n";

fn write(root: &Path, path: &str, text: &str) {
    let path = root.join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

/// Projet correct, dans lequel chaque test glisse un seul défaut.
fn project(files: &[(&str, &str)]) -> (TempDir, Manifest) {
    let directory = tempfile::tempdir().unwrap();
    for name in ["a", "b", "c"] {
        write(
            directory.path(),
            &format!("modules/{name}/Cargo.toml"),
            "[dependencies]\n",
        );
        write(directory.path(), &format!("modules/{name}/src/lib.rs"), "");
    }
    for (path, text) in files {
        write(directory.path(), path, text);
    }
    (directory, Manifest::parse(MANIFEST).unwrap())
}

fn violations(path: &str, text: &str) -> Vec<(PathBuf, usize)> {
    let (directory, manifest) = project(&[(path, text)]);
    let found = check(directory.path(), &manifest).unwrap();
    found.into_iter().map(|v| (v.file, v.line)).collect()
}

#[track_caller]
fn refused(path: &str, text: &str, line: usize) {
    assert_eq!(
        violations(path, text),
        [(PathBuf::from(path), line)],
        "{text}"
    );
}

#[track_caller]
fn accepted(path: &str, text: &str) {
    assert!(violations(path, text).is_empty(), "{text}");
}

#[test]
fn accepte_l_application_temoin() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/boutique");
    let manifest = Manifest::parse(&fs::read_to_string(root.join("fw.toml")).unwrap()).unwrap();
    assert_eq!(check(&root, &manifest).unwrap(), []);
    let found = shared_transactions(&root, &manifest).unwrap();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].name, "passer_commande");
    assert_eq!(
        (found[0].owner.as_str(), found[0].modules.as_slice()),
        ("commandes", &["catalogue".to_owned()][..])
    );
}

#[test]
fn protege_les_couches_internes() {
    refused(
        "modules/a/src/domain/mod.rs",
        "\nuse crate::application::Service;",
        2,
    );
    refused(
        "modules/a/src/domain/mod.rs",
        "fn f() { crate::adapters::run(); }",
        1,
    );
    refused(
        "modules/a/src/domain/order.rs",
        "use super::super::adapters::Db;",
        1,
    );
    refused(
        "modules/a/src/application/mod.rs",
        "use crate::{domain::Order,\n adapters::Db};",
        2,
    );
    refused("modules/a/src/application/mod.rs", "use axum::Router;", 1);
    refused(
        "modules/a/src/domain/mod.rs",
        "mod x { use super::super::adapters::Db; }",
        1,
    );
    accepted(
        "modules/a/src/application/mod.rs",
        "use crate::domain::Order;",
    );
    accepted(
        "modules/a/src/adapters/http.rs",
        "use crate::application::Service; use axum::Router;",
    );
    accepted("modules/a/src/domain/mod.rs", "mod x { use super::Order; }");
}

#[test]
fn inspecte_les_arguments_des_macros() {
    refused(
        "modules/a/src/domain/mod.rs",
        "fn f() { vec![crate::adapters::X]; }",
        1,
    );
    accepted(
        "modules/a/src/domain/mod.rs",
        "fn f() { println!(\"{}\", crate::domain::X); }",
    );
}

#[test]
fn protege_les_frontieres_entre_modules() {
    refused("modules/a/src/adapters/x.rs", "use b::Service;", 1);
    refused("modules/a/src/adapters/x.rs", "use c_contract::C;", 1);
    accepted("modules/a/src/adapters/x.rs", "use b_contract::B;");
    refused("modules/a/Cargo.toml", "[dependencies]\nb = \"1\"\n", 2);
    refused(
        "modules/a/Cargo.toml",
        "[dependencies]\nautre = { package = \"b\", version = \"1\" }\n",
        2,
    );
    refused(
        "modules/a/Cargo.toml",
        "[target.'cfg(unix)'.dependencies]\nc-contract = \"1\"\n",
        2,
    );
}

#[test]
fn garde_les_contrats_sans_technique() {
    let cargo = ("contracts/b/Cargo.toml", "[dependencies]\n");
    let source = (
        "contracts/b/src/lib.rs",
        "pub trait B { fn f(&self, t: &sea_orm::DatabaseTransaction); }",
    );
    let (directory, manifest) = project(&[cargo, source]);
    assert_eq!(check(directory.path(), &manifest).unwrap().len(), 1);
}

#[test]
fn exige_des_transactions_explicites() {
    let file = "modules/a/src/application/mod.rs";
    accepted(file, "fn f(t: T) { t.begin_shared(\"x\", &[\"b\"]); }");
    refused(file, "fn f(t: T) { t.begin_shared(\"x\", &[\"c\"]); }", 1);
    refused(file, "fn f(t: T) {\n t.begin_shared(\"x\", modules); }", 2);
}

#[test]
fn distingue_une_analyse_impossible() {
    let (directory, manifest) = project(&[("modules/a/src/x.rs", "\nfn {")]);
    let error = check(directory.path(), &manifest).unwrap_err();
    assert!(
        matches!(error, AnalysisError::Syntax { line: 2, .. }),
        "{error}"
    );
    fs::remove_dir_all(directory.path().join("modules/a")).unwrap();
    assert!(matches!(
        check(directory.path(), &manifest),
        Err(AnalysisError::Read { .. })
    ));
}

#[test]
fn applique_les_limites_du_manifeste() {
    let source = "pub fn courte() {}\npub fn longue(a: bool) {\n    if a && !a {}\n    match a {\n        true => {}\n        false => {}\n    }\n}\n";
    let (directory, _) = project(&[("modules/a/src/adapters/x.rs", source)]);
    let count = |limits: &str| {
        let manifest = Manifest::parse(&format!("{MANIFEST}[limits]\n{limits}\n")).unwrap();
        let found = check(directory.path(), &manifest).unwrap();
        found
            .iter()
            .map(|v| (v.line, v.message.clone()))
            .collect::<Vec<_>>()
    };
    assert!(count("").is_empty());
    assert!(count("lignes_par_fichier = 8\nlignes_par_fonction = 7\ncomplexite = 4").is_empty());
    assert_eq!(count("lignes_par_fichier = 7")[0].0, 1);
    assert_eq!(count("lignes_par_fonction = 6")[0].0, 2);
    let complexity = count("complexite = 3");
    assert_eq!(complexity.len(), 1);
    assert!(
        complexity[0].1.contains("longue de complexité 4"),
        "{complexity:?}"
    );
}

/// Une correspondance simple compte une fois, quel que soit le nombre de ses lignes.
#[test]
fn compte_une_fois_une_correspondance() {
    let complexity = |last: &str| {
        let source = format!(
            "pub fn nom(a: u8) -> u8 {{\n    match a {{\n        0 => 1,\n        1 => 2,\n        2 => 3,\n        {last}\n    }}\n}}\n"
        );
        let (directory, _) = project(&[("modules/a/src/adapters/x.rs", &source)]);
        let manifest = format!("{MANIFEST}[limits]\ncomplexite = 1\n");
        let found = check(directory.path(), &Manifest::parse(&manifest).unwrap()).unwrap();
        found[0].message.clone()
    };
    assert!(complexity("_ => 4,").contains("complexité 2"));
    assert!(complexity("_ => { calcul() }").contains("complexité 4"));
    assert!(complexity("n if n > 9 => 4,\n        _ => 5,").contains("complexité 5"));
}

/// Le même contrôle, sur un projet qui déclare l'organisation N-tiers.
#[track_caller]
fn n_tiers(path: &str, text: &str, is_accepted: bool) {
    let (directory, _) = project(&[(path, text)]);
    let manifest = MANIFEST.replace("hexagonal", "n-tiers");
    let found = check(directory.path(), &Manifest::parse(&manifest).unwrap()).unwrap();
    assert_eq!(found.is_empty(), is_accepted, "{path} : {text} : {found:?}");
}

#[test]
fn applique_les_regles_n_tiers() {
    for (layer, forbidden) in [
        ("models", "use crate::repositories::x::X;"),
        ("models", "use imbolo_data::sea_orm::Set;"),
        ("repositories", "use crate::services::x::X;"),
        ("repositories", "use axum::Json;"),
        ("services", "use crate::controllers::x::X;"),
        ("services", "use sea_orm::Set;"),
        ("controllers", "use crate::repositories::x::X;"),
        ("controllers", "use imbolo_data::sea_orm::Set;"),
    ] {
        n_tiers(&format!("modules/a/src/{layer}/x.rs"), forbidden, false);
    }
    for (layer, allowed) in [
        ("repositories", "use crate::models::x::X; use sea_orm::Set;"),
        ("services", "use crate::repositories::x::X;"),
        ("controllers", "use crate::services::x::X; use axum::Json;"),
    ] {
        n_tiers(&format!("modules/a/src/{layer}/x.rs"), allowed, true);
    }
}

#[test]
fn refuse_un_dossier_de_l_autre_organisation() {
    refused("modules/a/src/services/x.rs", "fn f() {}", 1);
    n_tiers("modules/a/src/domain/x.rs", "fn f() {}", false);
    accepted("modules/a/src/outils/x.rs", "fn f() {}");
}

#[test]
fn un_monolithe_utilise_directement_un_module_declare() {
    let found = |text: &str, deployment: &str| {
        let (directory, _) = project(&[("modules/a/src/adapters/x.rs", text)]);
        let manifest = MANIFEST.replace("monolithe-modulaire", deployment);
        let manifest = Manifest::parse(&manifest).unwrap();
        check(directory.path(), &manifest).unwrap().len()
    };
    assert_eq!(found("use b::contract::B;", "monolithe"), 0);
    assert_eq!(found("use c::contract::C;", "monolithe"), 1);
    assert_eq!(found("use b::contract::B;", "monolithe-modulaire"), 1);
}

#[test]
fn une_transaction_repartie_demande_une_decision() {
    let source = "fn f(t: T) { t.begin_shared(\"x\", &[\"b\"]); }";
    let (directory, _) = project(&[("modules/a/src/application/mod.rs", source)]);
    let found = |manifest: &str| {
        let manifest = Manifest::parse(manifest).unwrap();
        check(directory.path(), &manifest).unwrap().len()
    };
    let distant = MANIFEST.replace("[modules.b]", "[modules.b]\nexecution = \"service\"");
    let decided = format!("{distant}[modules.a.transactions]\nx = \"saga\"\n");
    assert_eq!(
        (found(MANIFEST), found(&distant), found(&decided)),
        (0, 1, 0)
    );
}
