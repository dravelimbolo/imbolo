//! Commande `fw migrate`.

use std::io::IsTerminal;
use std::process::{Command, ExitCode};

use anyhow::{Context, bail};
use clap::{Args, Subcommand};
use inquire::Confirm;

use crate::project::Project;

#[derive(Debug, Args)]
pub struct Arguments {
    #[command(subcommand)]
    action: Option<Action>,
}

#[derive(Debug, Subcommand)]
enum Action {
    /// Applique les migrations en attente (action par défaut)
    Up {
        /// Limite l'action à un module
        #[arg(long, value_name = "NOM")]
        module: Option<String>,
    },
    /// Affiche l'état de chaque migration, sans rien modifier
    Status {
        /// Limite l'action à un module
        #[arg(long, value_name = "NOM")]
        module: Option<String>,
    },
    /// Annule les dernières migrations d'un module : des données peuvent être perdues
    Down {
        /// Module concerné
        #[arg(long, value_name = "NOM")]
        module: String,
        /// Nombre de migrations à annuler
        #[arg(long, default_value_t = 1, value_parser = clap::value_parser!(u32).range(1..))]
        steps: u32,
        /// Confirme la perte éventuelle de données
        #[arg(long)]
        yes: bool,
    },
}

pub fn run(project: &Project, arguments: Arguments) -> anyhow::Result<ExitCode> {
    let arguments = match arguments.action.unwrap_or(Action::Up { module: None }) {
        Action::Up { module } => with_module("up", module),
        Action::Status { module } => with_module("status", module),
        Action::Down { module, steps, yes } => {
            if !yes && !confirm(&module, steps)? {
                bail!("annulation abandonnée, rien n'a été modifié");
            }
            vec!["down".to_owned(), module, steps.to_string()]
        }
    };
    launch(project, arguments)
}

/// Lance le programme de migration du projet.
pub fn launch(project: &Project, arguments: Vec<String>) -> anyhow::Result<ExitCode> {
    if !project.root.join("generated/migrate/Cargo.toml").is_file() {
        bail!("aucune migration dans ce projet, ou câblage périmé : lancer fw generate wiring");
    }
    let status = Command::new("cargo")
        .args(["run", "--quiet", "--package", "migrate", "--"])
        .args(arguments)
        .current_dir(&project.root)
        .status()
        .context("lancement de cargo impossible")?;
    Ok(if status.success() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

pub fn with_module(action: &str, module: Option<String>) -> Vec<String> {
    std::iter::once(action.to_owned()).chain(module).collect()
}

fn confirm(module: &str, steps: u32) -> anyhow::Result<bool> {
    if !std::io::stdin().is_terminal() {
        bail!("cette action peut supprimer des données : la confirmer avec --yes");
    }
    let question =
        format!("Annuler {steps} migration(s) de {module} ? Des données peuvent être perdues");
    Confirm::new(&question)
        .with_default(false)
        .prompt()
        .context("annulation abandonnée")
}
