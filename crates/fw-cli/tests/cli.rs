//! Tests du binaire `fw`, exécuté comme par un utilisateur.

use std::process::Command;

fn fw(arguments: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_fw"))
        .args(arguments)
        .output()
        .expect("le binaire fw doit pouvoir démarrer")
}

#[test]
fn affiche_sa_version() {
    let output = fw(&["--version"]);
    assert!(output.status.success());
    let expected = format!("fw {}\n", env!("CARGO_PKG_VERSION"));
    assert_eq!(String::from_utf8_lossy(&output.stdout), expected);
}

#[test]
fn affiche_le_nom_du_framework_dans_l_aide() {
    let output = fw(&["--help"]);
    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).contains("Imbolo"));
}

#[test]
fn refuse_une_commande_inconnue() {
    assert!(!fw(&["inconnue"]).status.success());
}
