//! `fw generate resource` sur un projet neuf, avec chaque base disponible.

#![allow(clippy::unwrap_used)]

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

fn command(program: &str, directory: &Path, arguments: &[&str]) -> Command {
    let mut command = Command::new(program);
    command
        .args(arguments)
        .current_dir(directory)
        .env(
            "CARGO_TARGET_DIR",
            concat!(env!("CARGO_TARGET_TMPDIR"), "/migrate"),
        )
        .env_remove("BASE_URL")
        .stdin(Stdio::null());
    command
}

fn fw(directory: &Path, arguments: &[&str]) -> Output {
    command(env!("CARGO_BIN_EXE_fw"), directory, arguments)
        .output()
        .unwrap()
}

#[track_caller]
fn succeeds(output: &Output) {
    let text = [&output.stdout[..], &output.stderr[..]].concat();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&text)
    );
}

fn snapshot(directory: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut found = BTreeMap::new();
    for entry in fs::read_dir(directory).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            found.insert(path.clone(), Vec::new());
            found.extend(snapshot(&path));
        } else {
            found.insert(path.clone(), fs::read(path).unwrap());
        }
    }
    found
}

/// `url` est l'adresse du serveur, inutile pour SQLite.
fn scenario(database: &str, url: Option<String>) {
    let run = |program: &str, directory: &Path, arguments: &[&str]| {
        let mut command = command(program, directory, arguments);
        command.envs(url.iter().map(|url| ("FW_CATALOGUE_DATABASE_URL", url)));
        command.output().unwrap()
    };
    let fw =
        |directory: &Path, arguments: &[&str]| run(env!("CARGO_BIN_EXE_fw"), directory, arguments);
    let parent = tempfile::tempdir().unwrap();
    let create = ["new", "essai", "--no-git", "--database", database];
    succeeds(&fw(parent.path(), &create));
    let root = parent.path().join("essai");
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
}

#[test]
fn le_crud_fonctionne_sur_chaque_base() {
    scenario("sqlite", None);
    for (database, variable) in [
        ("postgres", "FW_TEST_POSTGRES_URL"),
        ("mysql", "FW_TEST_MYSQL_URL"),
    ] {
        match std::env::var(variable) {
            Ok(url) => scenario(database, Some(url)),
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
        let output = fw(&root, &[&["generate", "resource"], arguments].concat());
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

    // Conflit découvert après plusieurs écritures : tout est défait.
    let test = root.join("app/tests/produits_produits.rs");
    fs::write(&test, "// à moi\n").unwrap();
    refused(&["Produit", "nom:text"]);
    fs::remove_file(&test).unwrap();

    succeeds(&fw(&root, &["generate", "resource", "Produit", "nom:text"]));
    let domain = root.join("modules/produits/src/domain/produit.rs");
    fs::write(&domain, "// règles écrites à la main\n").unwrap();
    refused(&["Produit", "nom:text"]);
}
