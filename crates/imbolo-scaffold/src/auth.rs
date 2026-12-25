//! Ajout des comptes à un projet.

use std::path::{Path, PathBuf};

use imbolo_manifest::{Database, InterfaceKind, Manifest};

use crate::workspace::{Workspace, reversible};
use crate::{ScaffoldError, client, mail};

const FILES: [(&str, &str); 5] = [
    (
        "contracts/auth/Cargo.toml",
        include_str!("../templates/auth/contract.Cargo.toml.txt"),
    ),
    (
        "contracts/auth/src/lib.rs",
        include_str!("../templates/auth/contract.rs.txt"),
    ),
    (
        "modules/auth/Cargo.toml",
        include_str!("../templates/auth/Cargo.toml.txt"),
    ),
    (
        "modules/auth/src/lib.rs",
        include_str!("../templates/auth/lib.rs.txt"),
    ),
    (
        "app/tests/auth.rs",
        include_str!("../templates/auth/test.rs.txt"),
    ),
];

macro_rules! page {
    ($name:literal) => {
        (
            concat!("modules/auth/templates/", $name, ".html"),
            include_str!(concat!(
                "../templates/auth/pages/templates/",
                $name,
                ".html"
            )),
        )
    };
}

/// Dossiers où un module trouve ses gabarits et ceux de tout le projet.
pub(crate) const ASKAMA: &str = include_str!("../templates/auth/pages/askama.toml");

/// Pages, ajoutées si le projet a des écrans rendus par le serveur.
const PAGES: [(&str, &str); 33] = [
    ("modules/auth/askama.toml", ASKAMA),
    (
        "modules/auth/src/pages.rs",
        include_str!("../templates/auth/pages/pages.rs.txt"),
    ),
    (
        "modules/auth/src/pages/administration.rs",
        include_str!("../templates/auth/pages/administration.rs.txt"),
    ),
    (
        "modules/auth/src/pages/groups.rs",
        include_str!("../templates/auth/pages/groups.rs.txt"),
    ),
    (
        "modules/auth/styles/administration.css",
        include_str!("../templates/auth/pages/styles/administration.css"),
    ),
    (
        "modules/auth/src/pages/security.rs",
        include_str!("../templates/auth/pages/security.rs.txt"),
    ),
    (
        "modules/auth/src/pages/external.rs",
        include_str!("../templates/auth/pages/external.rs.txt"),
    ),
    (
        "modules/auth/src/pages/messages.rs",
        include_str!("../templates/auth/pages/messages.rs.txt"),
    ),
    (
        "modules/auth/src/pages/preferences.rs",
        include_str!("../templates/auth/pages/preferences.rs.txt"),
    ),
    (
        "app/tests/auth_pages.rs",
        include_str!("../templates/auth/pages/test.rs.txt"),
    ),
    page!("administration"),
    page!("droits"),
    page!("groupes"),
    page!("groupe"),
    page!("groupe_suppression"),
    page!("compte_droits"),
    page!("connexion"),
    page!("preferences"),
    page!("inscription"),
    page!("compte"),
    page!("compte_nouveau"),
    page!("comptes"),
    page!("liaison"),
    page!("liaison_depart"),
    page!("liaison_retrait"),
    page!("message_envoye"),
    page!("mot_de_passe"),
    page!("mot_de_passe_choix"),
    page!("mot_de_passe_oublie"),
    page!("double_authentification"),
    page!("double_authentification_activation"),
    page!("double_authentification_retrait"),
    page!("codes_de_secours"),
];

/// Lignes propres aux pages, dans les fichiers communs.
const PAGE_LINES: [(&str, &str); 5] = [
    ("{{module}}", "mod pages;\n\n"),
    ("{{routes}}", ".merge(pages::routes(Arc::clone(&accounts)))"),
    ("{{askama}}", "askama.workspace = true\n"),
    ("{{axum}}", "axum.workspace = true\n"),
    ("{{serde}}", "serde.workspace = true\n"),
];

/// Lignes propres à un projet sans pages.
const API_LINES: [(&str, &str); 1] = [(
    "{{password_page}}",
    "        // Page de votre client, qui envoie le jeton à POST /auth/mot-de-passe/choix.\n        password_page: \"/mot-de-passe\",\n",
)];

/// Même ligne si un client fourni par `fw` a cette page.
const CLIENT_LINES: [(&str, &str); 1] = [(
    "{{password_page}}",
    "        // Page du client, qui envoie le jeton à POST /auth/mot-de-passe/choix.\n        password_page: \"/app/auth/mot-de-passe\",\n",
)];

/// Lignes propres à l'envoi de messages.
const MAIL_LINES: [(&str, &str); 4] = [
    ("{{mailer}}", ", mailer: Mailer"),
    ("{{with_mailer}}", ".with_mailer(mailer)"),
    ("{{use_mailer}}", "use imbolo_mail::Mailer;\n"),
    ("{{imbolo_mail}}", "imbolo-mail.workspace = true\n"),
];

/// Ajoute le module `auth`. Rend les fichiers écrits ou complétés.
///
/// # Errors
///
/// En cas d'échec, le projet retrouve son état initial.
pub fn add(
    root: &Path,
    manifest: &Manifest,
    database: Database,
) -> Result<Vec<PathBuf>, ScaffoldError> {
    let mut manifest = manifest.clone();
    manifest.add_module(imbolo_codegen::IDENTITY_MODULE, database)?;
    reversible(root, |workspace| write(workspace, &manifest))
}

fn write(workspace: &mut Workspace<'_>, manifest: &Manifest) -> Result<(), ScaffoldError> {
    let has_pages = manifest.has_interface(InterfaceKind::Server);
    let sends_messages = workspace.has_dependency(mail::CRATE)?;
    let password_page = match (has_pages, manifest.client()) {
        (true, _) => &[][..],
        (false, Some(_)) => &CLIENT_LINES[..],
        (false, None) => &API_LINES[..],
    };
    let lines = [
        (&PAGE_LINES[..], has_pages),
        (password_page, true),
        (&MAIL_LINES[..], sends_messages),
    ];
    let fill = |content: &str| {
        let mut text = content.to_owned();
        for (lines, is_kept) in lines {
            for (from, to) in lines {
                text = text.replace(from, if is_kept { to } else { "" });
            }
        }
        text.replace("{{password_page}}", "")
    };
    let pages = PAGES.iter().filter(|_| has_pages);
    for (path, content) in FILES.iter().chain(pages) {
        workspace.create(Path::new(path), &fill(content))?;
    }
    if manifest.client().is_some() {
        let project = imbolo_codegen::application_name(workspace.root())?;
        client::write_accounts(workspace, manifest, &project)?;
    }
    workspace.add_dependency("auth", "modules/auth")?;
    workspace.add_dependency("auth-contract", "contracts/auth")?;
    for package in ["imbolo-auth", "imbolo-data"] {
        workspace.add_framework_dependency(package)?;
    }
    workspace.save_manifest(manifest)
}
