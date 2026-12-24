//! Commande `fw demo`.

use std::io::IsTerminal;
use std::process::ExitCode;

use anyhow::{Context, bail};
use clap::Args;
use inquire::Confirm;

use super::migrate;
use crate::project::Project;

#[derive(Debug, Args)]
pub struct Arguments {
    /// Limite l'ajout à un module
    #[arg(long, value_name = "NOM")]
    module: Option<String>,
    /// Confirme l'ajout dans les bases configurées
    #[arg(long)]
    yes: bool,
}

pub fn run(project: &Project, arguments: Arguments) -> anyhow::Result<ExitCode> {
    if !arguments.yes && !confirm()? {
        bail!("ajout abandonné, rien n'a été modifié");
    }
    migrate::launch(project, migrate::with_module("demo", arguments.module))
}

fn confirm() -> anyhow::Result<bool> {
    if !std::io::stdin().is_terminal() {
        bail!("cette action écrit dans les bases configurées : la confirmer avec --yes");
    }
    Confirm::new("Ajouter des exemples dans les bases configurées ? Ne pas le faire en production")
        .with_default(false)
        .prompt()
        .context("ajout abandonné")
}
