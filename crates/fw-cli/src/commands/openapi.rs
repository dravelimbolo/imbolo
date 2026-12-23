//! Commande `fw openapi`.

use std::fs;
use std::path::PathBuf;
use std::process::ExitCode;

use anyhow::Context;
use clap::Args;

use crate::project::Project;

#[derive(Debug, Args)]
pub struct Arguments {
    /// Fichier à écrire
    #[arg(long, value_name = "FICHIER", default_value = "openapi.json")]
    output: PathBuf,
}

/// Lance l'application sans joindre aucune base et enregistre la description de ses URL.
pub fn run(project: &Project, arguments: &Arguments) -> anyhow::Result<ExitCode> {
    println!("Compilation...");
    let document = crate::client::describe(project)?;
    fs::write(&arguments.output, document)
        .with_context(|| format!("écriture de {}", arguments.output.display()))?;
    println!("Documentation écrite dans {}", arguments.output.display());
    Ok(ExitCode::SUCCESS)
}
