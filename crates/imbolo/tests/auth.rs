//! `fw add auth` sur un projet neuf.

#![allow(clippy::unwrap_used)]

mod common;

use std::fs;

use common::{fw, snapshot, succeeds};

#[test]
fn ajoute_des_comptes_prets_a_l_emploi() {
    adds_accounts("aucun", &["mail", "auth"]);
}

#[test]
fn ajoute_des_comptes_et_leurs_pages() {
    adds_accounts("serveur", &["auth", "mail"]);
}

#[test]
fn refuse_un_tableau_de_bord_sans_pages() {
    let parent = tempfile::tempdir().unwrap();
    succeeds(&fw(parent.path(), &["new", "essai", "--no-git"]));
    let root = parent.path().join("essai");
    let before = snapshot(&root);
    let refused = fw(&root, &["add", "dashboard"]);
    assert_eq!(refused.status.code(), Some(2));
    let message = String::from_utf8_lossy(&refused.stderr).into_owned();
    assert!(message.contains("--interface serveur"), "{message}");
    assert_eq!(snapshot(&root), before);
}

/// Les messages s'ajoutent avant ou après les comptes, avec le même résultat.
fn adds_accounts(interface: &str, additions: &[&str]) {
    let parent = tempfile::tempdir().unwrap();
    let create = ["new", "essai", "--no-git", "--interface", interface];
    succeeds(&fw(parent.path(), &create));
    let root = parent.path().join("essai");

    // Un fichier déjà présent : rien n'est écrit.
    let test = root.join("app/tests/auth.rs");
    fs::write(&test, "// à moi\n").unwrap();
    let before = snapshot(&root);
    assert_eq!(fw(&root, &["add", "auth"]).status.code(), Some(2));
    assert_eq!(snapshot(&root), before);
    fs::remove_file(&test).unwrap();

    for addition in additions {
        succeeds(&fw(&root, &["add", addition]));
    }
    // Aucun texte des comptes ne doit manquer en anglais.
    let manifest = root.join("fw.toml");
    let text = fs::read_to_string(&manifest).unwrap();
    let text = text.replacen("schema = 1", "schema = 1\nlangues = [\"fr\", \"en\"]", 1);
    fs::write(&manifest, text).unwrap();
    succeeds(&fw(&root, &["generate", "wiring"]));
    let module = fs::read_to_string(root.join("modules/auth/src/lib.rs")).unwrap();
    assert!(module.contains("with_mailer(mailer)"), "{module}");
    succeeds(&fw(&root, &["check", "--skip", "audit"]));
    let before = snapshot(&root);
    assert_eq!(fw(&root, &["add", "auth"]).status.code(), Some(2));
    assert_eq!(snapshot(&root), before);
}

#[test]
fn ne_modifie_pas_un_module_personnalise() {
    let parent = tempfile::tempdir().unwrap();
    succeeds(&fw(parent.path(), &["new", "essai", "--no-git"]));
    let root = parent.path().join("essai");
    succeeds(&fw(&root, &["add", "auth"]));
    let path = root.join("modules/auth/src/lib.rs");
    let module = fs::read_to_string(&path).unwrap();
    fs::write(&path, module.replace("settings())", "mine())")).unwrap();
    let before = snapshot(&root);
    let refused = fw(&root, &["add", "mail"]);
    assert_eq!(refused.status.code(), Some(2));
    let message = String::from_utf8_lossy(&refused.stderr).into_owned();
    assert!(message.contains("with_mailer(mailer)"), "{message}");
    assert_eq!(snapshot(&root), before);
}
