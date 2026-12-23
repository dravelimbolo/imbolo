//! `fw generate resource` sur un projet neuf, avec chaque base disponible.

#![allow(clippy::unwrap_used)]

mod common;

use std::fs;
use std::path::Path;

use common::{command, fw, snapshot, succeeds};
use fw_evolve::{Plan, Request};
use fw_manifest::Manifest;

/// Ce que voit un client de l'API : ses tests et sa documentation.
#[derive(PartialEq)]
struct Api {
    test: String,
    documentation: String,
}

/// Commandes lancées avec les adresses des bases.
struct Runner {
    /// Adresse du serveur, inutile pour SQLite.
    url: Option<String>,
}

impl Runner {
    fn run(&self, program: &str, directory: &Path, arguments: &[&str]) {
        let mut command = command(program, directory, arguments);
        for variable in ["FW_AUTH_DATABASE_URL", "FW_CATALOGUE_DATABASE_URL"] {
            command.envs(self.url.iter().map(|url| (variable, url)));
        }
        succeeds(&command.output().unwrap());
    }

    fn fw(&self, directory: &Path, arguments: &[&str]) {
        self.run(env!("CARGO_BIN_EXE_fw"), directory, arguments);
    }

    /// Contrôle un projet et rend ce que voit un client.
    fn verify(&self, root: &Path) -> Api {
        self.run("cargo", root, &["fmt", "--all", "--check"]);
        let lint = "clippy --quiet --workspace --all-targets -- -D warnings";
        self.run("cargo", root, &lint.split(' ').collect::<Vec<_>>());
        self.fw(root, &["check", "--only", "tests"]);
        self.fw(root, &["check", "--only", "architecture"]);
        self.fw(root, &["openapi", "--output", "openapi.json"]);
        let read = |path: &str| fs::read_to_string(root.join(path)).unwrap();
        Api {
            test: read("app/tests/catalogue_produits.rs"),
            documentation: read("openapi.json"),
        }
    }
}

fn scenario(code: &str, database: &str, interface: &str, url: Option<String>) -> Api {
    let runner = Runner { url };
    let parent = tempfile::tempdir().unwrap();
    let options = ["--no-git", "--database", database, "--code", code];
    let options = [&options[..], &["--interface", interface]].concat();
    let create = [&["new", "essai"][..], &options].concat();
    runner.fw(parent.path(), &create);
    let root = parent.path().join("essai");
    runner.fw(&root, &["add", "auth"]);
    for resource in [
        "Produit nom:text prix:int actif:bool note:text?",
        "LigneTarif remise:int? --public",
    ] {
        let words = ["generate", "resource"]
            .into_iter()
            .chain(resource.split(' '));
        let words = words.chain(["--module", "catalogue"]);
        runner.fw(&root, &words.collect::<Vec<_>>());
    }

    let api = runner.verify(&root);
    runner.run("cargo", &root, &["test", "--quiet", "--workspace"]);
    if code == "n-tiers" {
        become_hexagonal(&root);
        assert!(
            root.join("modules/catalogue/src/domain/produit.rs")
                .is_file()
        );
        assert!(api == runner.verify(&root), "l'évolution change l'API");
    }
    api
}

/// Transforme sur place. L'espace de travail séparé et le retour sont testés dans fw-evolve.
fn become_hexagonal(root: &Path) {
    let path = root.join("fw.toml");
    let manifest = Manifest::parse(&fs::read_to_string(&path).unwrap()).unwrap();
    let plan = Plan::compute(root, &manifest, &Request::Hexagonal).unwrap();
    fs::write(path, plan.manifest.to_string()).unwrap();
    plan.sources.apply(root).unwrap();
    plan.changes.apply(root).unwrap();
}

#[test]
fn le_crud_fonctionne_sur_chaque_base() {
    let hexagonal = scenario("hexagonal", "sqlite", "aucun", None);
    let n_tiers = scenario("n-tiers", "sqlite", "serveur", None);
    assert!(
        hexagonal == n_tiers,
        "l'API dépend de l'organisation ou des pages"
    );
    for (database, variable) in [
        ("postgres", "FW_TEST_POSTGRES_URL"),
        ("mysql", "FW_TEST_MYSQL_URL"),
    ] {
        match std::env::var(variable) {
            Ok(url) => drop(scenario("n-tiers", database, "aucun", Some(url))),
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
