//! Changement d'apparence d'un projet existant.

#![allow(clippy::unwrap_used)]

mod common;

use std::fs;
use std::path::Path;

use common::{fw, snapshot, succeeds};

const RESOURCE: [&str; 4] = ["generate", "resource", "Produit", "nom:text"];

/// Fichiers écrits par le développeur : écrans, modules et pages.
fn screens(root: &Path) -> Vec<std::collections::BTreeMap<std::path::PathBuf, Vec<u8>>> {
    let directories = ["app", "modules", "client/src/pages", "client/src/app"];
    directories.map(|path| snapshot(&root.join(path))).into()
}

#[test]
fn change_le_theme_sans_toucher_aux_ecrans() {
    for kind in ["react", "vue", "angular"] {
        let parent = tempfile::tempdir().unwrap();
        let create = ["new", "essai", "--no-git", "--interface", "serveur"];
        succeeds(&fw(parent.path(), &create));
        let root = &parent.path().join("essai");
        succeeds(&fw(root, &["add", "auth"]));
        succeeds(&fw(root, &["theme", "galet"]));
        // Un client ajouté ensuite garde le thème choisi.
        succeeds(&fw(root, &["add", kind]));
        succeeds(&fw(root, &RESOURCE));
        let (before, all) = (screens(root), snapshot(root));
        let tokens = root.join("interface/styles/tokens.css");
        assert!(fs::read_to_string(&tokens).unwrap().contains("Galet"));

        for theme in ["bootstrap", "registre", "neutre"] {
            succeeds(&fw(root, &["theme", theme]));
            assert_eq!(screens(root), before, "{kind} {theme}");
            let manifest = fs::read_to_string(root.join("fw.toml")).unwrap();
            assert!(manifest.contains(&format!("theme = \"{theme}\"")));
        }
        succeeds(&fw(root, &["theme", "galet"]));
        assert!(snapshot(root) == all, "{kind} : le projet a changé");
    }
}

#[test]
fn garde_une_apparence_personnalisee() {
    let parent = tempfile::tempdir().unwrap();
    let create = ["new", "essai", "--no-git", "--interface", "serveur"];
    succeeds(&fw(parent.path(), &create));
    let root = &parent.path().join("essai");
    let tokens = root.join("interface/styles/tokens.css");
    let text = fs::read_to_string(&tokens).unwrap();
    fs::write(&tokens, text.replace("#262626", "#202020")).unwrap();
    let before = snapshot(root);
    let refused = fw(root, &["theme", "registre"]);
    assert!(!refused.status.success());
    let message = String::from_utf8_lossy(&refused.stderr).into_owned();
    assert!(message.contains("interface/styles/tokens.css"), "{message}");
    assert_eq!(snapshot(root), before);
}

#[test]
fn demande_des_ecrans() {
    let parent = tempfile::tempdir().unwrap();
    let refused = fw(parent.path(), &["new", "essai", "--theme", "galet"]);
    assert!(!refused.status.success());
    succeeds(&fw(parent.path(), &["new", "essai", "--no-git"]));
    let root = &parent.path().join("essai");
    let refused = fw(root, &["theme", "galet"]);
    assert!(String::from_utf8_lossy(&refused.stderr).contains("fw add react"));
    succeeds(&fw(root, &["theme"]));
}
