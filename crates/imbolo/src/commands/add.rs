//! Commande `fw add`.

use std::path::PathBuf;
use std::process::ExitCode;

use clap::Subcommand;
use imbolo_manifest::{Database, InterfaceKind};

use crate::client;
use crate::project::Project;

#[derive(Debug, Subcommand)]
pub enum Addition {
    /// Comptes, sessions et rôles
    Auth,
    /// Espace d'administration : liste, formulaire et suppression de chaque ressource
    Admin,
    /// Page qui réunit les ressources du projet
    Dashboard,
    /// Envoi de messages, adresses confirmées et mot de passe oublié
    Mail,
    /// Client React séparé, relié à l'API
    React,
    /// Client Vue séparé, relié à l'API
    Vue,
    /// Client Angular séparé, relié à l'API
    Angular,
    /// Notifications envoyées aux navigateurs par WebSocket
    Websocket,
    /// Module d'un autre projet fw, montré avant d'être installé
    Module(super::module::Arguments),
}

const AUTH: &str = "Connexion disponible sur /api/v1/auth/connexion\n\
    Préparer la base : fw migrate\n\
    Créer le premier administrateur : fw superuser\n\
    L'inscription est fermée : l'ouvrir avec open_registration dans modules/auth/src/lib.rs";
const MAIL: &str = "En développement, les messages sont écrits dans le dossier messages\n\
    En production : définir FW_MAIL_URL, FW_MAIL_FROM et FW_PUBLIC_URL\n\
    Un module envoie un message en ajoutant `mailer: imbolo_mail::Mailer` à sa fonction build";
const WEBSOCKET: &str = "Flux disponible sur /notifications/flux, pour les personnes connectées\n\
    Essayer : POST /api/v1/notifications avec le rôle admin\n\
    Un module prévient une personne en ajoutant `depend_de = [\"notifications\"]` dans fw.toml\n\
    et `notifications: Arc<dyn Notifications>` à sa fonction build";
const DASHBOARD: &str = "Tableau de bord disponible sur /tableau-de-bord\n\
    Les ressources qui ont des pages s'y ajoutent seules";

const ADMIN: &str = "Espace d'administration disponible sur /administration\n\
    Ouvrir l'espace à une personne : lui donner le droit administration.ouvrir\n\
    Créer le premier administrateur : fw superuser\n\
    Choisir les icônes et les colonnes : interface/src/administration.rs";

fn add_client(
    project: &Project,
    kind: InterfaceKind,
) -> anyhow::Result<(Vec<PathBuf>, &'static str)> {
    let (files, unread) = imbolo_scaffold::client::add(&project.root, &project.manifest, kind)?;
    for resource in unread {
        eprintln!("{resource} : API écrite autrement que par fw, ses écrans restent à créer");
    }
    Ok((files, client::NEXT_STEPS))
}

pub fn run(project: &Project, addition: &Addition) -> anyhow::Result<ExitCode> {
    let database = project.manifest.defaults().database;
    let database = database.unwrap_or(Database::Sqlite);
    let (files, next) = match addition {
        Addition::Auth => {
            let files = imbolo_scaffold::auth::add(&project.root, &project.manifest, database)?;
            (files, AUTH)
        }
        Addition::Websocket => {
            let files =
                imbolo_scaffold::websocket::add(&project.root, &project.manifest, database)?;
            (files, WEBSOCKET)
        }
        Addition::React => add_client(project, InterfaceKind::React)?,
        Addition::Vue => add_client(project, InterfaceKind::Vue)?,
        Addition::Angular => add_client(project, InterfaceKind::Angular)?,
        Addition::Module(arguments) => return super::module::run(project, arguments),
        Addition::Mail => (
            imbolo_scaffold::mail::add(&project.root, &project.manifest)?,
            MAIL,
        ),
        Addition::Admin => {
            let files = imbolo_scaffold::admin::add(&project.root, &project.manifest)?;
            (files, ADMIN)
        }
        Addition::Dashboard => {
            let files = imbolo_scaffold::dashboard::add(&project.root, &project.manifest)?;
            (files, DASHBOARD)
        }
    };
    client::format(&project.root, &files);
    for file in files {
        println!("{}", file.display());
    }
    println!("\n{next}");
    Ok(ExitCode::SUCCESS)
}
