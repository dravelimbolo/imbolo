//! Installation d'un module pris dans un autre projet.

#![allow(clippy::unwrap_used)]

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use common::{command, fw, snapshot, succeeds};

fn create(parent: &Path, name: &str, options: &[&str]) -> PathBuf {
    succeeds(&fw(parent, &[&["new", name, "--no-git"], options].concat()));
    parent.join(name)
}

/// Projet d'une autre équipe, avec un module `catalogue`.
fn source(parent: &Path) -> PathBuf {
    let root = create(parent, "source", &[]);
    let resource = ["generate", "resource", "Produit", "nom:text"];
    succeeds(&fw(
        &root,
        &[&resource[..], &["--module", "catalogue", "--public"]].concat(),
    ));
    root
}

fn append(path: &Path, text: &str) {
    let content = fs::read_to_string(path).unwrap();
    fs::write(path, content + text).unwrap();
}

/// Refus attendu, sans aucun changement du projet.
#[track_caller]
fn refuses(root: &Path, arguments: &[&str], reason: &str) {
    let before = snapshot(root);
    let output = fw(root, &[&["add", "module"], arguments].concat());
    let text = String::from_utf8([output.stdout, output.stderr].concat()).unwrap();
    assert!(!output.status.success(), "{text}");
    assert!(text.contains(reason), "{text}");
    assert!(snapshot(root) == before, "le projet a changé : {text}");
}

#[test]
fn installe_un_module_depuis_un_depot() {
    let parent = tempfile::tempdir().unwrap();
    let source = source(parent.path());
    let git = |arguments: &[&str]| {
        let identity = [
            "-c",
            "user.name=essai",
            "-c",
            "user.email=essai@exemple.test",
        ];
        let arguments = [&identity[..], arguments].concat();
        succeeds(&command("git", &source, &arguments).output().unwrap());
    };
    git(&["init", "--quiet"]);
    git(&["add", "."]);
    git(&["commit", "--quiet", "--no-verify", "-m", "module"]);
    git(&["tag", "v1"]);
    // La version demandée est installée, pas la dernière.
    append(&source.join("modules/catalogue/src/lib.rs"), "\nerreur\n");
    git(&["commit", "--quiet", "--no-verify", "-am", "suite"]);

    let root = create(
        parent.path(),
        "cible",
        &["--database", "postgres", "--interface", "react"],
    );
    let address = format!("file://{}", source.display());
    let version = [&*address, "--version", "v1"];
    refuses(&root, &version, "modules/catalogue/src/domain/produit.rs");
    refuses(&root, &version, "--yes");

    succeeds(&fw(
        &root,
        &[&["add", "module"], &version[..], &["--yes"]].concat(),
    ));
    let manifest = fs::read_to_string(root.join("fw.toml")).unwrap();
    let expected = "[modules.catalogue]\ndatabase = \"postgres\"\nresources = [\"produit\"]";
    assert!(manifest.contains(expected), "{manifest}");
    assert!(
        root.join("client/src/pages/catalogue/produits/routes.ts")
            .is_file()
    );
    let read = |root: &Path| {
        succeeds(&fw(root, &["openapi", "--output", "openapi.json"]));
        fs::read_to_string(root.join("openapi.json")).unwrap()
    };
    assert!(read(&root).contains("/catalogue/produits/{id}"));
    refuses(&root, &version, "existe déjà");
}

#[test]
fn un_echec_rend_le_projet_a_son_etat_initial() {
    let parent = tempfile::tempdir().unwrap();
    let source = source(parent.path());
    let module = source.join("modules/catalogue");
    let root = create(parent.path(), "cible", &[]);
    let install = [source.to_str().unwrap(), "--yes"];

    let library = module.join("src/lib.rs");
    let valid = fs::read_to_string(&library).unwrap();
    append(&library, "\npub fn total() -> u8 {\n    \"douze\"\n}\n");
    fs::remove_file(root.join("Cargo.lock")).ok();
    refuses(&root, &install, "mismatched types");
    succeeds(
        &command("cargo", &root, &["generate-lockfile"])
            .output()
            .unwrap(),
    );
    refuses(&root, &install, "mismatched types");
    fs::write(&library, valid).unwrap();

    append(
        &module.join("src/domain/produit.rs"),
        "\nuse axum::Router;\n",
    );
    refuses(&root, &install, "modules/catalogue/src/domain/produit.rs:");
}

#[test]
fn refuse_un_module_inadapte_avant_toute_ecriture() {
    let parent = tempfile::tempdir().unwrap();
    let source = source(parent.path());
    let root = create(parent.path(), "cible", &[]);
    let layered = create(parent.path(), "couches", &["--code", "n-tiers"]);
    let install = [source.to_str().unwrap(), "--yes"];
    refuses(&layered, &install, "organisé en hexagonal");
    refuses(&root, &["ext::sh -c true", "--yes"], "ni une adresse Git");
    refuses(
        &root,
        &["https://exemple.test/a.git", "--version=--upload-pack=x"],
        "version invalide",
    );

    let manifest = source.join("fw.toml");
    let valid = fs::read_to_string(&manifest).unwrap();
    append(&manifest, "\n[modules.stock]\n");
    refuses(&root, &install, "catalogue, stock");
    let needed = valid.replace("resources =", "depend_de = [\"stock\"]\nresources =");
    fs::write(&manifest, needed + "\n[modules.stock]\n").unwrap();
    let chosen = [&install[..], &["--module", "catalogue"]].concat();
    refuses(&root, &chosen, "absents du projet : stock");
    fs::write(&manifest, valid).unwrap();

    let cargo = source.join("modules/catalogue/Cargo.toml");
    let valid = fs::read_to_string(&cargo).unwrap();
    for origin in ["path = \"/tmp/x\"", "git = \"https://exemple.test/x\""] {
        let line = format!("[dependencies]\nautre = {{ {origin} }}");
        fs::write(&cargo, valid.replace("[dependencies]", &line)).unwrap();
        refuses(&root, &install, "autre ne vient pas du registre");
    }
    fs::write(&cargo, valid).unwrap();

    fs::write(source.join("modules/catalogue/build.rs"), "fn main() {}\n").unwrap();
    refuses(
        &root,
        &install[..1],
        "exécute un programme pendant la compilation",
    );
    #[cfg(unix)]
    {
        let link = source.join("modules/catalogue/src/secret.rs");
        std::os::unix::fs::symlink("/etc/hostname", link).unwrap();
        refuses(&root, &install, "secret.rs est un lien");
    }
}
