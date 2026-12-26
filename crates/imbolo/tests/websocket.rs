//! `fw add websocket`, puis extraction du module qui tient les connexions.

#![allow(clippy::unwrap_used)]

mod common;

use std::fs;
use std::path::Path;

use common::{command, fw, snapshot, succeeds};

const PAGE: &str = "interface/templates/gabarits/page.html";

/// Module qui prévient une personne sans connaître WebSocket.
const GREETER: &str = r#"
//! Prévient une personne par le contrat des notifications.

use std::sync::Arc;

use axum::http::StatusCode;
use imbolo_runtime::Result;
use imbolo_runtime::access::{Access, Routes};
use imbolo_runtime::input::Input;
use notifications_contract::Notifications;
use serde::Deserialize;

pub struct Module {
    pub routes: Routes,
}

#[derive(Deserialize)]
struct Greeting {
    recipient: Option<i64>,
    message: String,
}

pub fn build(notifications: Arc<dyn Notifications>) -> Module {
    let greet = async move |Input(greeting): Input<Greeting>| -> Result<StatusCode> {
        let Greeting { recipient, message } = greeting;
        notifications.notify(recipient, message).await?;
        Ok(StatusCode::ACCEPTED)
    };
    Module {
        routes: Routes::new().post("/", Access::Role("admin"), greet),
    }
}
"#;

fn edit(path: &Path, from: &str, to: &str) {
    let text = fs::read_to_string(path).unwrap();
    assert!(text.contains(from), "{from}");
    fs::write(path, text.replace(from, to)).unwrap();
}

/// Les tests du projet passent désormais par ce module pour prévenir.
fn add_greeter(root: &Path) {
    let module = root.join("modules/accueil");
    fs::create_dir_all(module.join("src")).unwrap();
    fs::write(module.join("src/lib.rs"), GREETER.trim_start()).unwrap();
    let package = fs::read_to_string(root.join("modules/notifications/Cargo.toml")).unwrap();
    let package = package.replace("name = \"notifications\"", "name = \"accueil\"");
    let package = package.replace("async-trait.workspace = true\n", "");
    fs::write(module.join("Cargo.toml"), package).unwrap();
    let dependencies = "[workspace.dependencies]\n";
    let declared = format!("{dependencies}accueil = {{ path = \"modules/accueil\" }}\n");
    edit(&root.join("Cargo.toml"), dependencies, &declared);
    let manifest = root.join("fw.toml");
    let text = fs::read_to_string(&manifest).unwrap();
    let entry = "\n[modules.accueil]\ndatabase = \"sqlite\"\ndepend_de = [\"notifications\"]\n";
    fs::write(&manifest, text + entry).unwrap();
    edit(
        &root.join("app/tests/notifications.rs"),
        "\"/api/v1/notifications\", notify(recipient",
        "\"/api/v1/accueil\", notify(recipient",
    );
    succeeds(&fw(root, &["generate", "wiring"]));
}

/// `fw evolve` relance les tests du projet, connexions comprises, avant et après.
#[test]
fn previent_toujours_apres_une_extraction() {
    let parent = tempfile::tempdir().unwrap();
    let create = [
        "new",
        "essai",
        "--code",
        "hexagonal",
        "--interface",
        "aucun",
    ];
    succeeds(&fw(parent.path(), &create));
    let root = &parent.path().join("essai");
    succeeds(&fw(root, &["add", "auth"]));
    succeeds(&fw(root, &["add", "websocket"]));
    add_greeter(root);
    let run = |program: &str, arguments: &[&str]| {
        succeeds(&command(program, root, arguments).output().unwrap());
    };
    run("git", &["config", "user.name", "Test"]);
    run("git", &["config", "user.email", "test@example.invalid"]);
    run("cargo", &["fmt", "--all"]);
    run("cargo", &["generate-lockfile"]);
    run("git", &["add", "--all"]);
    run("git", &["commit", "--quiet", "--message", "départ"]);
    let evolve = ["evolve", "--module", "notifications"];
    let evolve = [&evolve[..], &["--to", "microservices", "--apply"]].concat();
    succeeds(&fw(root, &evolve));
}

#[test]
fn demande_des_comptes_et_respecte_une_page_personnalisee() {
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
    let refuses = |expected: &str| {
        let before = snapshot(root);
        let refused = fw(root, &["add", "websocket"]);
        assert_eq!(refused.status.code(), Some(2));
        let message = String::from_utf8_lossy(&refused.stderr).into_owned();
        assert!(message.contains(expected), "{message}");
        assert_eq!(snapshot(root), before);
    };
    refuses("fw add auth");
    succeeds(&fw(root, &["add", "auth"]));
    let main = "<main class=\"contenu\"";
    edit(&root.join(PAGE), main, "<main class=\"large\"");
    refuses("id=\"notifications\"");
    edit(&root.join(PAGE), "<main class=\"large\"", main);
    succeeds(&fw(root, &["add", "websocket"]));
}
