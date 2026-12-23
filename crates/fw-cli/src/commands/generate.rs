//! Commande `fw generate`.

use std::process::ExitCode;

use clap::Subcommand;
use fw_codegen::Changes;

use crate::project::Project;

#[derive(Debug, Subcommand)]
pub enum Target {
    /// Met à jour le câblage des modules selon fw.toml
    Wiring,
}

pub fn run(project: &Project, target: &Target) -> anyhow::Result<ExitCode> {
    match target {
        Target::Wiring => wiring(project),
    }
}

fn wiring(project: &Project) -> anyhow::Result<ExitCode> {
    let files = fw_codegen::generate(&project.root, &project.manifest)?;
    let changes = Changes::compute(&project.root, files)?;
    if changes.actions().is_empty() {
        println!("Câblage : déjà à jour");
    }
    for (path, action) in changes.actions() {
        println!("{action:<10} {}", path.display());
    }
    changes.apply(&project.root)?;
    Ok(ExitCode::SUCCESS)
}
