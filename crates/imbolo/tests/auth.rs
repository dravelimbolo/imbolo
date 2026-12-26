//! `fw add auth` sur un projet neuf.

#![allow(clippy::unwrap_used)]

mod common;

use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::Stdio;

use common::{command, fw, snapshot, succeeds};

#[test]
fn ajoute_des_comptes_prets_a_l_emploi() {
    adds_accounts("aucun", &["mail", "auth"], false);
}

#[test]
fn ajoute_des_comptes_et_leurs_pages() {
    adds_accounts("serveur", &["auth", "mail", "admin"], true);
}

#[test]
fn cree_un_super_utilisateur() {
    let parent = tempfile::tempdir().unwrap();
    succeeds(&fw(
        parent.path(),
        &["new", "essai", "--no-git", "--interface", "aucun"],
    ));
    let root = parent.path().join("essai");
    let refused = superuser(&root, &["--email", "ada@exemple.fr"], "");
    assert!(refused.1.contains("fw add auth"), "{refused:?}");
    succeeds(&fw(&root, &["add", "auth"]));

    let ada = ["--email", "ada@exemple.fr"];
    let password = "une phrase assez longue\n";
    let pending = superuser(&root, &ada, password);
    assert!(
        pending.1.contains("lancer d'abord fw migrate"),
        "{pending:?}"
    );
    succeeds(&fw(&root, &["migrate"]));
    let short = superuser(&root, &ada, "court\n");
    assert!(!short.0 && short.1.contains("12 caractères"), "{short:?}");
    let created = superuser(&root, &ada, password);
    assert!(created.0, "{created:?}");
    // Le relancer ne change ni le rôle ni le mot de passe.
    let again = superuser(&root, &ada, "une tout autre phrase\n");
    assert!(
        again.0 && again.1.contains("déjà administrateur"),
        "{again:?}"
    );
}

/// Rend le succès et tout ce qui est affiché. Le mot de passe arrive par l'entrée.
fn superuser(root: &Path, arguments: &[&str], input: &str) -> (bool, String) {
    let arguments = [&["superuser"], arguments].concat();
    let mut process = command(env!("CARGO_BIN_EXE_fw"), root, &arguments)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // Un refus peut arriver avant la lecture de l'entrée.
    let _ = process.stdin.take().unwrap().write_all(input.as_bytes());
    let output = process.wait_with_output().unwrap();
    let text = [output.stdout, output.stderr].concat();
    let text = String::from_utf8(text).unwrap();
    assert!(input.is_empty() || !text.contains(input.trim()), "{text}");
    (output.status.success(), text)
}

#[test]
fn refuse_un_tableau_de_bord_sans_pages() {
    let parent = tempfile::tempdir().unwrap();
    succeeds(&fw(
        parent.path(),
        &["new", "essai", "--no-git", "--interface", "aucun"],
    ));
    let root = parent.path().join("essai");
    let before = snapshot(&root);
    let refused = fw(&root, &["add", "dashboard"]);
    assert_eq!(refused.status.code(), Some(2));
    let message = String::from_utf8_lossy(&refused.stderr).into_owned();
    assert!(message.contains("--interface serveur"), "{message}");
    assert_eq!(snapshot(&root), before);
}

/// Les messages s'ajoutent avant ou après les comptes, avec le même résultat.
fn adds_accounts(interface: &str, additions: &[&str], opens: bool) {
    let parent = tempfile::tempdir().unwrap();
    let create = [
        "new",
        "essai",
        "--no-git",
        "--no-auth",
        "--interface",
        interface,
    ];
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
    let path = root.join("modules/auth/src/lib.rs");
    let module = fs::read_to_string(&path).unwrap();
    assert!(module.contains("with_mailer(mailer)"), "{module}");
    let closed = "open_registration: false";
    assert!(module.contains(closed), "{module}");
    if opens {
        fs::write(&path, module.replace(closed, "open_registration: true")).unwrap();
    }
    succeeds(&fw(&root, &["check", "--skip", "audit"]));
    let before = snapshot(&root);
    assert_eq!(fw(&root, &["add", "auth"]).status.code(), Some(2));
    assert_eq!(snapshot(&root), before);
}

#[test]
fn ne_modifie_pas_un_module_personnalise() {
    let parent = tempfile::tempdir().unwrap();
    succeeds(&fw(
        parent.path(),
        &["new", "essai", "--no-git", "--interface", "aucun"],
    ));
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
