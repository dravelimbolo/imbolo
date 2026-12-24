//! Ajout des notifications par WebSocket à un projet.

use std::path::{Path, PathBuf};

use imbolo_manifest::{Database, InterfaceKind, Manifest};

use crate::ScaffoldError;
use crate::workspace::{Workspace, reversible};

const MODULE: &str = "notifications";
const PAGE: &str = "interface/templates/gabarits/page.html";

const FILES: [(&str, &str); 5] = [
    (
        "contracts/notifications/Cargo.toml",
        include_str!("../templates/websocket/contract.Cargo.toml.txt"),
    ),
    (
        "contracts/notifications/src/lib.rs",
        include_str!("../templates/websocket/contract.rs.txt"),
    ),
    (
        "modules/notifications/Cargo.toml",
        include_str!("../templates/websocket/Cargo.toml.txt"),
    ),
    (
        "modules/notifications/src/lib.rs",
        include_str!("../templates/websocket/lib.rs.txt"),
    ),
    (
        "app/tests/notifications.rs",
        include_str!("../templates/websocket/test.rs.txt"),
    ),
];

const SCRIPT: (&str, &str) = (
    "modules/notifications/src/notifications.js",
    include_str!("../templates/websocket/notifications.js"),
);

const ASSET: &str = ".asset(\"/pages/notifications.js\", \"text/javascript; charset=utf-8\", include_str!(\"notifications.js\"))";

/// Le script n'est chargé que pour une personne connectée, seule à pouvoir ouvrir le flux.
const PAGE_EDITS: [(&str, &str); 2] = [
    (
        "  <main class=\"contenu\" id=\"contenu\" tabindex=\"-1\">\n",
        "  <main class=\"contenu\" id=\"contenu\" tabindex=\"-1\">\n    {% if frame.is_signed_in() %}<div class=\"notifications\" id=\"notifications\" role=\"log\" aria-label=\"Notifications\"></div>{% endif %}\n",
    ),
    (
        "</head>\n",
        "  {% if frame.is_signed_in() %}<script src=\"/notifications/pages/notifications.js\" defer></script>{% endif %}\n</head>\n",
    ),
];

/// Ajoute le module `notifications`. Rend les fichiers écrits ou complétés.
///
/// # Errors
///
/// En cas d'échec, le projet retrouve son état initial. Le module `auth` est nécessaire : un
/// flux appartient toujours à une personne connectée.
pub fn add(
    root: &Path,
    manifest: &Manifest,
    database: Database,
) -> Result<Vec<PathBuf>, ScaffoldError> {
    if !manifest
        .modules()
        .contains_key(imbolo_codegen::IDENTITY_MODULE)
    {
        return Err(ScaffoldError::MissingAccounts);
    }
    let mut manifest = manifest.clone();
    manifest.add_module(MODULE, database)?;
    reversible(root, |workspace| write(workspace, &manifest))
}

fn write(workspace: &mut Workspace<'_>, manifest: &Manifest) -> Result<(), ScaffoldError> {
    let has_pages = manifest.has_interface(InterfaceKind::Server);
    let asset = if has_pages { ASSET } else { "" };
    for (path, content) in FILES {
        workspace.create(Path::new(path), &content.replace("{{asset}}", asset))?;
    }
    if has_pages {
        workspace.create(Path::new(SCRIPT.0), SCRIPT.1)?;
        for (from, to) in PAGE_EDITS {
            workspace.replace(Path::new(PAGE), from, to)?;
        }
    }
    workspace.replace(
        Path::new("app/Cargo.toml"),
        "[dev-dependencies]\n",
        "[dev-dependencies]\nfutures-util.workspace = true\ntokio-tungstenite.workspace = true\n",
    )?;
    workspace.add_dependency(MODULE, "modules/notifications")?;
    workspace.add_dependency("notifications-contract", "contracts/notifications")?;
    workspace.add_external_dependency("futures-util", "0.3")?;
    workspace.add_external_dependency("tokio-tungstenite", "0.29")?;
    workspace.save_manifest(manifest)
}
