//! Événements entre deux modules d'un projet généré.

#![allow(clippy::unwrap_used)]

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use common::{command, succeeds};

const CONTRACT: &str = r#"//! Événements des commandes.

use fw_runtime::event::Event;
use serde::{Deserialize, Serialize};

/// Une commande vient d'être enregistrée.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommandePassee {
    pub reference: String,
    pub quantite: i64,
}

impl Event for CommandePassee {
    const NAME: &'static str = "commandes.passee";
}
"#;

const HANDLER: &str = r#"//! Réactions du stock aux événements.

use async_trait::async_trait;
use commandes_contract::CommandePassee;
use fw_data::events::Handler;
use fw_data::sea_orm::{ActiveModelTrait, ActiveValue::Set, DatabaseTransaction};

use super::persistence::mouvement::ActiveModel;

/// Enregistre une sortie de stock par commande.
pub struct SortieDeStock;

#[async_trait]
impl Handler<CommandePassee> for SortieDeStock {
    async fn handle(
        &self,
        event: CommandePassee,
        transaction: &DatabaseTransaction,
    ) -> fw_runtime::Result<()> {
        let row = ActiveModel {
            reference: Set(event.reference),
            quantite: Set(-event.quantite),
            ..Default::default()
        };
        let saved = row.insert(transaction).await;
        saved.map(drop).map_err(|error| fw_data::error(&error))
    }
}
"#;

const INSERT: &str = "        let saved = row(content).insert(&self.database).await;
        saved.map(Into::into).map_err(|e| fw_data::error(&e))";
const INSERT_AND_RECORD: &str = "        let failed = |e| fw_data::error(&e);
        let event = CommandePassee {
            reference: content.reference.clone(),
            quantite: content.quantite,
        };
        let transaction = self.database.begin().await.map_err(failed)?;
        let saved = row(content).insert(&transaction).await.map_err(failed)?;
        self.events.record(&transaction, &event).await?;
        transaction.commit().await.map_err(failed)?;
        Ok(saved.into())";

/// Passe par l'API, comme un client : la réaction arrive après un court délai.
const HTTP_TEST: &str = r#"//! Une commande sort du stock.

mod support;

use std::time::Duration;

use serde_json::{Value, json};
use support::App;

#[tokio::test]
async fn une_commande_sort_du_stock_une_seule_fois() {
    let app = App::start();
    let reference = format!("r-{}", std::process::id());
    let order = json!({ "reference": reference, "quantite": 3 });
    assert_eq!(app.post("/commandes/commandes", order).await.0, 201);
    let mut found: Vec<Value> = Vec::new();
    for _ in 0..100 {
        let (_, page) = app.get("/stock/mouvements?size=100").await;
        let page = page.as_array().unwrap().iter();
        found = page.filter(|m| m["reference"] == reference.as_str()).cloned().collect();
        if !found.is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert_eq!(found.len(), 1);
    assert_eq!(found[0]["quantite"], -3);
}
"#;

struct Project {
    _directory: tempfile::TempDir,
    root: PathBuf,
}

impl Project {
    fn new() -> Self {
        let directory = tempfile::tempdir().unwrap();
        run(
            env!("CARGO_BIN_EXE_fw"),
            directory.path(),
            "new essai --no-git",
        );
        let project = Self {
            root: directory.path().join("essai"),
            _directory: directory,
        };
        for resource in ["Commande --module commandes", "Mouvement --module stock"] {
            let fields = "reference:text quantite:int --public";
            project.fw(&format!("generate resource {resource} {fields}"));
        }
        project
    }

    fn fw(&self, arguments: &str) {
        run(env!("CARGO_BIN_EXE_fw"), &self.root, arguments);
    }

    fn edit(&self, path: &str, changes: &[(&str, &str)]) {
        let path = self.root.join(path);
        let mut text = fs::read_to_string(&path).unwrap();
        for (from, to) in changes {
            assert!(text.contains(from), "{} : {from}", path.display());
            text = text.replacen(from, to, 1);
        }
        fs::write(path, text).unwrap();
    }

    fn write(&self, path: &str, text: &str) {
        let path = self.root.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    /// Ce qu'un développeur écrit pour publier et recevoir un événement.
    fn connect(&self) {
        self.edit(
            "fw.toml",
            &[
                ("monolithe-modulaire", "evenementiel"),
                (
                    "[modules.stock]\n",
                    "[modules.stock]\necoute = [\"commandes\"]\n",
                ),
            ],
        );
        let contract = "commandes-contract = { path = \"contracts/commandes\" }\nfw-runtime";
        self.edit("Cargo.toml", &[("fw-runtime", contract)]);
        self.write("contracts/commandes/src/lib.rs", CONTRACT);
        let cargo = "[package]\nname = \"commandes-contract\"\nversion.workspace = true\nedition.workspace = true\npublish.workspace = true\n\n[dependencies]\nfw-runtime.workspace = true\nserde.workspace = true\n\n[lints]\nworkspace = true\n";
        self.write("contracts/commandes/Cargo.toml", cargo);
        for module in ["commandes", "stock"] {
            let dependency = (
                "[dependencies]\n",
                "[dependencies]\ncommandes-contract.workspace = true\n",
            );
            self.edit(&format!("modules/{module}/Cargo.toml"), &[dependency]);
        }
        self.publish();
        self.subscribe();
        self.write("app/tests/sortie_de_stock.rs", HTTP_TEST);
        self.fw("generate wiring");
        run("cargo", &self.root, "fmt --all");
    }

    fn publish(&self) {
        let import = "use fw_data::migration::Migrations;";
        self.edit(
            "modules/commandes/src/lib.rs",
            &[
                (
                    import,
                    "use fw_data::events::Events;\nuse fw_data::migration::Migrations;",
                ),
                (
                    "database: DatabaseConnection",
                    "database: DatabaseConnection, events: Events",
                ),
                (
                    "resources::routes(&database)",
                    "resources::routes(&database, &events)",
                ),
            ],
        );
        self.edit(
            "modules/commandes/src/adapters/persistence/commande.rs",
            &[
                ("use fw_data::migration", "use commandes_contract::CommandePassee;\nuse fw_data::events::Events;\nuse fw_data::migration"),
                ("QuerySelect,", "QuerySelect, TransactionTrait,"),
                ("repository(database: DatabaseConnection)", "repository(database: DatabaseConnection, events: Events)"),
                ("Repository { database }", "Repository { database, events }"),
                ("    database: DatabaseConnection,\n}", "    database: DatabaseConnection,\n    events: Events,\n}"),
                (INSERT, INSERT_AND_RECORD),
            ],
        );
    }

    fn subscribe(&self) {
        self.write("modules/stock/src/adapters/evenements.rs", HANDLER);
        self.edit(
            "modules/stock/src/adapters/mod.rs",
            &[("pub mod", "pub mod evenements;\npub mod")],
        );
        self.edit(
            "modules/stock/src/lib.rs",
            &[
                ("use fw_data::migration", "use fw_data::events::Subscriptions;\nuse fw_data::migration"),
                ("    pub routes: Routes,\n", "    pub routes: Routes,\n    pub subscriptions: Subscriptions,\n"),
                (
                    "        routes: resources::routes(&database),\n",
                    "        routes: resources::routes(&database),\n        subscriptions: Subscriptions::new(\"stock\", database).on(adapters::evenements::SortieDeStock),\n",
                ),
            ],
        );
    }

    fn verify(&self) {
        run(
            "cargo",
            &self.root,
            "clippy --quiet --workspace --all-targets -- -D warnings",
        );
        self.fw("check --only architecture");
        self.fw("check --only tests");
    }
}

fn run(program: &str, directory: &Path, arguments: &str) {
    let arguments: Vec<_> = arguments.split(' ').collect();
    succeeds(&command(program, directory, &arguments).output().unwrap());
}

#[test]
fn un_module_reagit_a_un_autre() {
    let project = Project::new();
    project.connect();
    project.verify();
}
