//! `fw migrate` sur un projet neuf auquel on ajoute un module à la main.

#![allow(clippy::unwrap_used)]

use std::fs;
use std::path::Path;
use std::process::{Command, Output, Stdio};

const MODULE: &str = r#"
use imbolo_runtime::access::{Access, Routes};
use imbolo_data::migration::{Migrations, prelude::*, schema};
use imbolo_data::sea_orm::DatabaseConnection;

pub struct Module {
    pub routes: Routes,
}

pub fn build(database: DatabaseConnection) -> Module {
    let check = async move || format!("{:?}", database.ping().await.is_ok());
    Module { routes: Routes::new().get("/{id}", Access::Public, check) }
}

pub fn migrations() -> Migrations {
    vec![Box::new(Create)]
}

struct Create;

impl MigrationName for Create {
    fn name(&self) -> &'static str {
        "m0001_creer_notes"
    }
}

#[async_trait::async_trait]
impl MigrationTrait for Create {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let mut table = Table::create();
        manager.create_table(table.table(Alias::new("notes")).col(schema::pk_auto("id")).to_owned()).await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager.drop_table(Table::drop().table(Alias::new("notes")).to_owned()).await
    }
}
"#;

fn fw(directory: &Path, arguments: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_fw"))
        .args(arguments)
        .current_dir(directory)
        .env(
            "CARGO_TARGET_DIR",
            concat!(env!("CARGO_TARGET_TMPDIR"), "/migrate"),
        )
        .stdin(Stdio::null())
        .output()
        .unwrap()
}

#[track_caller]
fn succeeds(directory: &Path, arguments: &[&str]) -> String {
    let output = fw(directory, arguments);
    assert!(output.status.success(), "{arguments:?} {output:?}");
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn applique_consulte_et_annule() {
    let parent = tempfile::tempdir().unwrap();
    succeeds(
        parent.path(),
        &["new", "essai", "--no-git", "--interface", "aucun"],
    );
    let root = parent.path().join("essai");
    assert_eq!(
        fw(&root, &["migrate"]).status.code(),
        Some(2),
        "aucune migration"
    );

    fs::create_dir_all(root.join("modules/notes/src")).unwrap();
    fs::write(root.join("modules/notes/src/lib.rs"), MODULE).unwrap();
    let cargo = "[package]\nname = \"notes\"\nversion = \"0.1.0\"\nedition = \"2024\"\n[dependencies]\nasync-trait.workspace = true\nimbolo-runtime.workspace = true\nimbolo-data.workspace = true\n";
    fs::write(root.join("modules/notes/Cargo.toml"), cargo).unwrap();
    let append = |file: &str, from: &str, to: &str| {
        let text = fs::read_to_string(root.join(file)).unwrap();
        fs::write(root.join(file), text.replace(from, to)).unwrap();
    };
    append(
        "fw.toml",
        "[defaults]",
        "[modules.notes]\ndatabase = \"sqlite\"\n\n[defaults]",
    );
    let dependency = "notes = { path = \"modules/notes\" }\nreqwest =";
    append("Cargo.toml", "reqwest =", dependency);
    succeeds(&root, &["generate", "wiring"]);

    assert!(succeeds(&root, &["migrate", "status"]).contains("en attente  m0001_creer_notes"));
    assert!(succeeds(&root, &["migrate"]).contains("1 migration(s) appliquée(s)"));
    assert!(succeeds(&root, &["migrate", "up", "--module", "notes"]).contains("0 migration(s)"));
    let down = ["migrate", "down", "--module", "notes"];
    let refused = fw(&root, &down);
    assert_eq!(refused.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&refused.stderr).contains("--yes"));
    assert!(succeeds(&root, &["migrate", "status"]).contains("appliquée   m0001_creer_notes"));
    assert!(succeeds(&root, &[&down[..], &["--yes"]].concat()).contains("en attente"));
    assert_eq!(
        fw(&root, &["migrate", "up", "--module", "absent"])
            .status
            .code(),
        Some(1)
    );

    // L'application s'ouvre avec sa base, migrée automatiquement pendant les tests.
    succeeds(&root, &["check", "--only", "tests"]);
}
