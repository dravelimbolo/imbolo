//! `fw doctor` explique les problèmes sans rien modifier ni révéler.

#![allow(clippy::unwrap_used)]

use std::fs;
use std::path::Path;
use std::process::{Command, Output, Stdio};

fn fw(directory: &Path, arguments: &[&str], url: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_fw"))
        .args(arguments)
        .current_dir(directory)
        .env("FW_PRODUITS_DATABASE_URL", url)
        .stdin(Stdio::null())
        .output()
        .unwrap()
}

#[test]
fn diagnostique_sans_reveler_de_secret() {
    let parent = tempfile::tempdir().unwrap();
    let url = "mysql://root:motdepasse@localhost/x";
    assert!(
        fw(
            parent.path(),
            &[
                "new",
                "essai",
                "--database",
                "postgres",
                "--interface",
                "aucun"
            ],
            url
        )
        .status
        .success()
    );
    let root = parent.path().join("essai");
    let resource = ["generate", "resource", "Produit", "nom:text", "--public"];
    assert!(fw(&root, &resource, url).status.success());
    let wiring = root.join("generated/wiring/src/lib.rs");
    let edited = fs::read_to_string(&wiring).unwrap() + "// modifié\n";
    fs::write(&wiring, &edited).unwrap();

    let output = fw(&root, &["doctor"], url);
    assert_eq!(output.status.code(), Some(1));
    let text = String::from_utf8([output.stdout, output.stderr].concat()).unwrap();
    for expected in [
        "aucun commit",
        "modifié à la main",
        "ne désigne pas une base postgres",
    ] {
        assert!(text.contains(expected), "{expected}\n{text}");
    }
    assert_eq!(
        text.matches("problème :").count(),
        text.matches("solution :").count()
    );
    assert!(!text.contains("motdepasse"), "{text}");
    assert_eq!(fs::read_to_string(&wiring).unwrap(), edited);
}

/// Sans cette fonction, aucune action ne serait notée et rien ne le dirait.
#[test]
fn signale_un_module_de_comptes_sans_journal() {
    let parent = tempfile::tempdir().unwrap();
    assert!(fw(parent.path(), &["new", "essai"], "").status.success());
    let root = parent.path().join("essai");
    let diagnosis = || String::from_utf8(fw(&root, &["doctor"], "").stdout).unwrap();
    let missing = "le contrat auth ne reçoit pas les actions";
    let text = diagnosis();
    assert!(
        text.contains("Journal") && !text.contains(missing),
        "{text}"
    );

    let contract = root.join("contracts/auth/src/lib.rs");
    let text = fs::read_to_string(&contract).unwrap();
    let old = text.replace("async fn note(", "async fn other(");
    fs::write(&contract, old).unwrap();
    let text = diagnosis();
    assert!(
        text.contains(missing) && text.contains("ajouter la fonction note"),
        "{text}"
    );
}

#[test]
fn reste_utile_hors_d_un_projet() {
    let empty = tempfile::tempdir().unwrap();
    let output = fw(empty.path(), &["doctor"], "");
    assert_eq!(output.status.code(), Some(1));
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(text.contains("Rust") && text.contains("fw new"), "{text}");
}
