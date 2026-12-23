//! `fw add auth` sur un projet neuf.

#![allow(clippy::unwrap_used)]

mod common;

use std::fs;

use common::{fw, snapshot, succeeds};

#[test]
fn ajoute_des_comptes_prets_a_l_emploi() {
    let parent = tempfile::tempdir().unwrap();
    succeeds(&fw(parent.path(), &["new", "essai", "--no-git"]));
    let root = parent.path().join("essai");

    // Un fichier déjà présent : rien n'est écrit.
    let test = root.join("app/tests/auth.rs");
    fs::write(&test, "// à moi\n").unwrap();
    let before = snapshot(&root);
    assert_eq!(fw(&root, &["add", "auth"]).status.code(), Some(2));
    assert_eq!(snapshot(&root), before);
    fs::remove_file(&test).unwrap();

    succeeds(&fw(&root, &["add", "auth"]));
    succeeds(&fw(&root, &["check", "--skip", "audit"]));
    let before = snapshot(&root);
    assert_eq!(fw(&root, &["add", "auth"]).status.code(), Some(2));
    assert_eq!(snapshot(&root), before);
}
