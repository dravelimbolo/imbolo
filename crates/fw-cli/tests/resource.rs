//! `fw generate resource` sur un projet neuf, avec chaque base disponible.

#![allow(clippy::unwrap_used)]

mod common;

use std::fs;
use std::path::Path;

use common::{command, fw, snapshot, succeeds};

/// Ce que voit un client de l'API : ses tests et sa documentation.
#[derive(PartialEq)]
struct Api {
    test: String,
    documentation: String,
}

/// `url` est l'adresse du serveur, inutile pour SQLite.
fn scenario(code: &str, database: &str, url: Option<String>) -> Api {
    let run = |program: &str, directory: &Path, arguments: &[&str]| {
        let mut command = command(program, directory, arguments);
        for variable in ["FW_AUTH_DATABASE_URL", "FW_CATALOGUE_DATABASE_URL"] {
            command.envs(url.iter().map(|url| (variable, url)));
        }
        command.output().unwrap()
    };
    let fw =
        |directory: &Path, arguments: &[&str]| run(env!("CARGO_BIN_EXE_fw"), directory, arguments);
    let parent = tempfile::tempdir().unwrap();
    let options = ["--no-git", "--database", database, "--code", code];
    let create = [&["new", "essai"][..], &options].concat();
    succeeds(&fw(parent.path(), &create));
    let root = parent.path().join("essai");
    succeeds(&fw(&root, &["add", "auth"]));
    let product = [
        "generate",
        "resource",
        "Produit",
        "nom:text",
        "prix:int",
        "actif:bool",
        "note:text?",
    ];
    succeeds(&fw(
        &root,
        &[&product[..], &["--module", "catalogue"]].concat(),
    ));
    let line = [
        "generate",
        "resource",
        "LigneTarif",
        "remise:int?",
        "--public",
        "--module",
        "catalogue",
    ];
    succeeds(&fw(&root, &line));

    succeeds(&run("cargo", &root, &["fmt", "--all", "--check"]));
    let lint = [
        "clippy",
        "--quiet",
        "--workspace",
        "--all-targets",
        "--",
        "-D",
        "warnings",
    ];
    succeeds(&run("cargo", &root, &lint));
    succeeds(&fw(&root, &["check", "--only", "tests"]));
    succeeds(&run("cargo", &root, &["test", "--quiet", "--workspace"]));
    succeeds(&fw(&root, &["check", "--only", "architecture"]));
    succeeds(&fw(&root, &["openapi", "--output", "openapi.json"]));
    let read = |path: &str| fs::read_to_string(root.join(path)).unwrap();
    Api {
        test: read("app/tests/catalogue_produits.rs"),
        documentation: read("openapi.json"),
    }
}

#[test]
fn le_crud_fonctionne_sur_chaque_base() {
    let hexagonal = scenario("hexagonal", "sqlite", None);
    let n_tiers = scenario("n-tiers", "sqlite", None);
    assert!(hexagonal == n_tiers, "l'API dépend de l'organisation");
    for (database, variable) in [
        ("postgres", "FW_TEST_POSTGRES_URL"),
        ("mysql", "FW_TEST_MYSQL_URL"),
    ] {
        match std::env::var(variable) {
            Ok(url) => drop(scenario("n-tiers", database, Some(url))),
            Err(_) => assert!(
                std::env::var_os("FW_TEST_ALL_DATABASES").is_none(),
                "{variable}"
            ),
        }
    }
}

#[test]
fn un_refus_ne_laisse_aucune_trace() {
    let parent = tempfile::tempdir().unwrap();
    succeeds(&fw(parent.path(), &["new", "essai", "--no-git"]));
    let root = parent.path().join("essai");
    let refused = |arguments: &[&str]| {
        let before = snapshot(&root);
        let output = fw(
            &root,
            &[&["generate", "resource", "--public"], arguments].concat(),
        );
        assert_eq!(output.status.code(), Some(2), "{arguments:?} {output:?}");
        assert_eq!(snapshot(&root), before, "{arguments:?}");
    };
    for arguments in [
        &["produit", "nom:text"][..],
        &["Produit"],
        &["Produit", "nom"],
        &["Produit", "nom:date"],
        &["Produit", "id:int"],
        &["Produit", "type:text"],
        &["Produit", "a:int", "a:text"],
        &["Produit", "a:int", "--module", "../x"],
    ] {
        refused(arguments);
    }

    // Sans comptes, des URL protégées ne serviraient à personne.
    let before = snapshot(&root);
    let output = fw(&root, &["generate", "resource", "Produit", "nom:text"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("fw add auth"));
    assert_eq!(snapshot(&root), before);

    // Conflit découvert après plusieurs écritures : tout est défait.
    let test = root.join("app/tests/produits_produits.rs");
    fs::write(&test, "// à moi\n").unwrap();
    refused(&["Produit", "nom:text"]);
    fs::remove_file(&test).unwrap();

    succeeds(&fw(
        &root,
        &["generate", "resource", "Produit", "nom:text", "--public"],
    ));
    let domain = root.join("modules/produits/src/domain/produit.rs");
    fs::write(&domain, "// règles écrites à la main\n").unwrap();
    refused(&["Produit", "nom:text"]);
}
