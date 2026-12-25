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
        let create = [
            "new",
            "essai",
            "--no-git",
            "--no-auth",
            "--interface",
            "serveur",
        ];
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

        for theme in [
            "tailwind",
            "material",
            "bootstrap",
            "registre",
            "neutre",
            "riviere",
        ] {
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
fn garde_les_paquets_du_developpeur() {
    let parent = tempfile::tempdir().unwrap();
    let create = ["new", "essai", "--no-git", "--interface", "react"];
    succeeds(&fw(parent.path(), &create));
    let root = &parent.path().join("essai");
    let package = root.join("client/package.json");
    let own = "    \"zod\": \"^4.0.0\"";
    let text = fs::read_to_string(&package).unwrap();
    let text = text.replacen(
        "\n  },\n  \"devDep",
        &format!(",\n{own}\n  }},\n  \"devDep"),
        1,
    );
    assert!(text.contains(own));
    fs::write(&package, &text).unwrap();

    let changed = fw(root, &["theme", "material"]);
    succeeds(&changed);
    assert!(String::from_utf8_lossy(&changed.stdout).contains("npm install --prefix client"));
    let themed = fs::read_to_string(&package).unwrap();
    assert!(themed.contains(own) && themed.contains("@mui/material"));
    succeeds(&fw(root, &["theme", "riviere"]));
    assert_eq!(fs::read_to_string(&package).unwrap(), text);
}

#[test]
fn garde_une_apparence_personnalisee() {
    let parent = tempfile::tempdir().unwrap();
    let create = [
        "new",
        "essai",
        "--no-git",
        "--no-auth",
        "--interface",
        "serveur",
    ];
    succeeds(&fw(parent.path(), &create));
    let root = &parent.path().join("essai");
    let tokens = root.join("interface/styles/tokens.css");
    let text = fs::read_to_string(&tokens).unwrap();
    fs::write(&tokens, text.replace("#5cc4a4", "#5cc4a5")).unwrap();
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
    let refused = fw(
        parent.path(),
        &["new", "essai", "--interface", "aucun", "--theme", "galet"],
    );
    assert!(!refused.status.success());
    succeeds(&fw(
        parent.path(),
        &["new", "essai", "--no-git", "--interface", "aucun"],
    ));
    let root = &parent.path().join("essai");
    let refused = fw(root, &["theme", "galet"]);
    assert!(String::from_utf8_lossy(&refused.stderr).contains("fw add react"));
    succeeds(&fw(root, &["theme"]));
}

#[test]
fn un_echec_rend_les_images_du_theme() {
    let parent = tempfile::tempdir().unwrap();
    let create = [
        "new",
        "essai",
        "--no-git",
        "--no-auth",
        "--interface",
        "serveur",
    ];
    succeeds(&fw(
        parent.path(),
        &[&create[..], &["--theme", "bootstrap"]].concat(),
    ));
    let root = &parent.path().join("essai");
    // Un fichier généré modifié à la main arrête la commande après le retrait des images.
    let wiring = root.join("generated/wiring/src/lib.rs");
    let text = fs::read_to_string(&wiring).unwrap();
    fs::write(&wiring, text + "\n// à la main\n").unwrap();
    let before = snapshot(root);
    let output = fw(root, &["theme", "neutre"]);
    assert!(!output.status.success());
    assert!(snapshot(root) == before, "le projet a changé");
}
