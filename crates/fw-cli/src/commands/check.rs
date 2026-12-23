//! Commande `fw check`.

use std::process::ExitCode;

use crate::project::Project;

/// Affiche les règles enfreintes. Le code de sortie vaut 1 s'il y en a.
pub fn run(project: &Project) -> anyhow::Result<ExitCode> {
    let violations = fw_arch::check(&project.root, &project.manifest)?;
    if violations.is_empty() {
        println!(
            "Architecture : conforme ({} modules)",
            project.manifest.modules().len()
        );
        return Ok(ExitCode::SUCCESS);
    }
    for violation in &violations {
        eprintln!("{violation}");
    }
    eprintln!("Architecture : {} règle(s) enfreinte(s)", violations.len());
    Ok(ExitCode::FAILURE)
}
