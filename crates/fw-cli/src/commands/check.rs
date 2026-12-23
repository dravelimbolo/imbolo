//! Commande `fw check`.

use std::process::ExitCode;

use clap::Args;

use crate::project::Project;

#[derive(Debug, Args)]
pub struct Arguments {
    /// Lance aussi tous les processus et exécute les tests, quelle que soit l'architecture
    #[arg(long)]
    tests: bool,
}

/// Affiche les règles enfreintes. Le code de sortie vaut 1 s'il y en a.
pub fn run(project: &Project, arguments: &Arguments) -> anyhow::Result<ExitCode> {
    let violations = fw_arch::check(&project.root, &project.manifest)?;
    if violations.is_empty() {
        println!(
            "Architecture : conforme ({} modules)",
            project.manifest.modules().len()
        );
        if arguments.tests {
            let target = fw_evolve::target_directory(&project.root);
            fw_evolve::verify(&project.root, &project.manifest, &target)?;
            println!("Tests : réussis");
        }
        return Ok(ExitCode::SUCCESS);
    }
    for violation in &violations {
        eprintln!("{violation}");
    }
    eprintln!("Architecture : {} règle(s) enfreinte(s)", violations.len());
    Ok(ExitCode::FAILURE)
}
