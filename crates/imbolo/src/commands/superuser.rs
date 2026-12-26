//! Commande `fw superuser`.

use std::process::ExitCode;

use anyhow::bail;
use clap::Args;

use super::migrate;
use crate::project::Project;

#[derive(Debug, Args)]
pub struct Arguments {
    /// Adresse électronique de l'administrateur, demandée si elle est absente
    #[arg(long, value_name = "ADRESSE")]
    email: Option<String>,
    /// Rend administrateur un compte existant, sans poser la question
    #[arg(long)]
    promote: bool,
}

/// Le mot de passe est demandé par le programme du projet : il ne passe jamais en argument.
pub fn run(project: &Project, arguments: Arguments) -> anyhow::Result<ExitCode> {
    let modules = project.manifest.modules();
    if !modules.contains_key(imbolo_codegen::IDENTITY_MODULE) {
        bail!("ce projet n'a pas de comptes : lancer d'abord fw add auth, puis fw migrate");
    }
    let promote = arguments.promote.then(|| "--promote".to_owned());
    let command = std::iter::once("superuser".to_owned());
    let command = command.chain(arguments.email).chain(promote);
    migrate::launch(project, command.collect())
}
