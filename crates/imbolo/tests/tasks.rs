//! Tâches de fond d'un projet généré, en monolithe puis dans un service séparé.

#![allow(clippy::unwrap_used)]

mod common;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use common::{command, succeeds};
use imbolo_evolve::{Plan, Request, verify};
use imbolo_manifest::Manifest;

/// L'exemple de `docs/taches.md`.
const JOBS: &str = r#"//! Tâches du catalogue.

use std::sync::Arc;

use async_trait::async_trait;
use imbolo_runtime::job::{Attempt, Job, Worker};
use serde::{Deserialize, Serialize};

use super::produit::ProduitRepository;

/// Produit à vérifier après sa création.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VerifierProduit {
    pub produit_id: i64,
}

impl Job for VerifierProduit {
    const NAME: &'static str = "catalogue.verifier_produit";
}

/// Bilan de chaque nuit.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Bilan;

impl Job for Bilan {
    const NAME: &'static str = "catalogue.bilan";
}

/// Fait les tâches du catalogue.
#[derive(Clone)]
pub struct Verification {
    pub produits: Arc<dyn ProduitRepository>,
}

#[async_trait]
impl Worker<VerifierProduit> for Verification {
    async fn run(&self, job: VerifierProduit, _: Attempt) -> imbolo_runtime::Result<()> {
        let Some(mut produit) = self.produits.find(job.produit_id).await? else {
            return Ok(());
        };
        // Un second essai ne change rien, ni les produits que relisent les autres tests.
        if produit.content.nom == "Lampe" {
            produit.content.nom += " (vérifié)";
            self.produits.update(produit.id, produit.content).await?;
        }
        Ok(())
    }
}

#[async_trait]
impl Worker<Bilan> for Verification {
    async fn run(&self, _: Bilan, _: Attempt) -> imbolo_runtime::Result<()> {
        self.produits.count(&Default::default()).await.map(drop)
    }
}
"#;

const INSERT: &str = "        let saved = row(content).insert(&self.database).await;
        saved.map(Into::into).map_err(|e| imbolo_data::error(&e))";
const INSERT_AND_ADD: &str = "        let failed = |e| imbolo_data::error(&e);
        let transaction = self.database.begin().await.map_err(failed)?;
        let saved = row(content).insert(&transaction).await.map_err(failed)?;
        let job = VerifierProduit { produit_id: saved.id };
        imbolo_data::tasks::add(&transaction, &job).await?;
        transaction.commit().await.map_err(failed)?;
        Ok(saved.into())";

const TASKS: &str = "        routes: resources::routes(&database),
        tasks: Tasks::new(database)
            .on::<VerifierProduit>(work.clone())
            .planned(Schedule::daily(3, 0).zone(\"Europe/Paris\"), &Bilan, work),
";

/// Passe par l'API, comme un client : la tâche est faite après un court délai.
const HTTP_TEST: &str = r#"//! Un produit créé est vérifié ensuite.

mod support;

use std::time::Duration;

use serde_json::json;
use support::App;

#[tokio::test]
async fn un_produit_cree_est_verifie_ensuite() {
    let app = App::start();
    let (status, created) = app.post("/api/v1/catalogue/produits", json!({ "nom": "Lampe" })).await;
    assert_eq!((status, &created["nom"]), (201, &json!("Lampe")));
    let path = format!("/api/v1/catalogue/produits/{}", created["id"]);
    let mut name = json!(null);
    for _ in 0..100 {
        name = app.get(&path).await.1["nom"].clone();
        if name != "Lampe" {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert_eq!(name, "Lampe (vérifié)");
}
"#;

fn run(program: &str, directory: &Path, arguments: &str) {
    let arguments: Vec<_> = arguments.split(' ').collect();
    succeeds(&command(program, directory, &arguments).output().unwrap());
}

fn edit(path: &Path, changes: &[(&str, &str)]) {
    let mut text = fs::read_to_string(path).unwrap();
    for (from, to) in changes {
        assert!(text.contains(from), "{} : {from}", path.display());
        text = text.replacen(from, to, 1);
    }
    fs::write(path, text).unwrap();
}

/// Ce qu'un développeur écrit pour confier une tâche et la faire.
fn write_tasks(root: &Path) {
    let module = root.join("modules/catalogue/src");
    fs::write(module.join("application/taches.rs"), JOBS).unwrap();
    edit(
        &module.join("application/mod.rs"),
        &[("pub mod produit;", "pub mod produit;\npub mod taches;")],
    );
    edit(
        &module.join("adapters/persistence/produit.rs"),
        &[
            ("QuerySelect,", "QuerySelect, TransactionTrait,"),
            (
                "use crate::domain",
                "use crate::application::taches::VerifierProduit;\nuse crate::domain",
            ),
            (INSERT, INSERT_AND_ADD),
        ],
    );
    edit(
        &module.join("lib.rs"),
        &[
            (
                "use imbolo_data::migration::Migrations;",
                "use application::taches::{Bilan, Verification, VerifierProduit};\nuse imbolo_data::migration::Migrations;\nuse imbolo_data::tasks::Tasks;\nuse imbolo_runtime::job::Schedule;",
            ),
            (
                "    pub routes: Routes,\n",
                "    pub routes: Routes,\n    pub tasks: Tasks,\n",
            ),
            (
                "    Module {\n        routes",
                "    let produits = adapters::persistence::produit::repository(database.clone());\n    let work = Verification { produits };\n    Module {\n        routes",
            ),
            ("        routes: resources::routes(&database),\n", TASKS),
        ],
    );
    fs::write(root.join("app/tests/verification.rs"), HTTP_TEST).unwrap();
}

fn manifest(root: &Path) -> Manifest {
    Manifest::parse(&fs::read_to_string(root.join("fw.toml")).unwrap()).unwrap()
}

/// Les mêmes tests passent quand le module devient un service, envoi de fichier compris.
fn extract(root: &Path) {
    let request = Request::Extract {
        module: "catalogue".to_owned(),
        decisions: BTreeMap::new(),
    };
    let plan = Plan::compute(root, &manifest(root), &request).unwrap();
    fs::write(root.join("fw.toml"), plan.manifest.to_string()).unwrap();
    plan.changes.apply(root).unwrap();
    verify(root, &manifest(root), &target()).unwrap();
}

fn target() -> PathBuf {
    Path::new(env!("CARGO_TARGET_TMPDIR")).join("taches")
}

#[test]
fn un_module_fait_ses_taches_en_dehors_des_demandes() {
    let fw = env!("CARGO_BIN_EXE_fw");
    let directory = tempfile::tempdir().unwrap();
    run(fw, directory.path(), "new essai --no-git --interface aucun");
    let root = directory.path().join("essai");
    run(
        fw,
        &root,
        "generate resource Produit nom:text photo:file? --module catalogue --public",
    );
    write_tasks(&root);
    run(fw, &root, "generate demo catalogue");
    run("cargo", &root, "fmt --all");
    let lint = "clippy --quiet --workspace --all-targets -- -D warnings";
    run("cargo", &root, lint);
    run(fw, &root, "check --only architecture");
    run(fw, &root, "check --only tests");
    extract(&root);
    run("cargo", &root, lint);
    // Les exemples restent disponibles pour un module extrait.
    run(fw, &root, "migrate");
    run(fw, &root, "demo --yes --module catalogue");
}
