//! Application d'une extraction.

use std::fs;
use std::path::Path;

use fw_manifest::{FILE_NAME, Manifest};
use uuid::Uuid;

use crate::git::{Repository, Worktree};
use crate::verify::{evolution_target, verify};
use crate::{EvolveError, Plan, Request};

/// Ligne de commit qui permet de retrouver une évolution, même après un rebase.
pub(crate) const EVOLUTION_TRAILER: &str = "Fw-Evolution";

/// Évolution vérifiée, prête à être fusionnée.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Applied {
    /// Branche créée.
    pub branch: String,
    /// Commit de la transformation.
    pub commit: String,
}

/// Extrait un module sur une branche dédiée, si les mêmes tests passent avant et après.
///
/// # Errors
///
/// En cas d'échec, ni le dossier ni les branches du développeur ne changent.
pub fn apply(
    root: &Path,
    manifest: &Manifest,
    request: &Request,
    progress: &mut dyn FnMut(&str),
) -> Result<Applied, EvolveError> {
    let repository = Repository::open(root)?;
    repository.ensure_clean()?;
    let undecided: Vec<_> = Plan::compute(root, manifest, request)?
        .undecided()
        .map(|t| t.name.clone())
        .collect();
    if !undecided.is_empty() {
        return Err(EvolveError::Undecided(undecided));
    }
    let branch = format!("evolution/{}-microservices", request.module);
    if repository.has_branch(&branch) {
        return Err(EvolveError::BranchExists(branch));
    }

    let worktree = repository.worktree()?;
    let target = evolution_target(root);
    progress("Tests avant la transformation");
    verify(worktree.path(), manifest, &target)
        .and_then(|()| ensure_expected(&worktree, |_| false))
        .map_err(|error| EvolveError::FailedBefore(Box::new(error)))?;
    progress("Transformation puis mêmes tests");
    let commit = transform(&worktree, manifest, request, &target)
        .map_err(|error| EvolveError::FailedAfter(Box::new(error)))?;
    repository.create_branch(&branch, &commit)?;
    Ok(Applied { branch, commit })
}

fn transform(
    worktree: &Worktree,
    manifest: &Manifest,
    request: &Request,
    target: &Path,
) -> Result<String, EvolveError> {
    let root = worktree.path();
    let plan = Plan::compute(root, manifest, request)?;
    let announced = plan.files();
    fs::write(root.join(FILE_NAME), plan.manifest.to_string())
        .map_err(EvolveError::io(FILE_NAME))?;
    plan.changes.apply(root).map_err(crate::PlanError::from)?;
    verify(root, &plan.manifest, target)?;
    ensure_expected(worktree, |path| announced.contains_key(path))?;
    worktree.commit(&format!(
        "refactor: extraire {} en service séparé\n\n{EVOLUTION_TRAILER}: {}",
        request.module,
        Uuid::new_v4()
    ))
}

/// Refuse tout fichier modifié sans avoir été annoncé, dont le code métier.
pub(crate) fn ensure_expected(
    worktree: &Worktree,
    expected: impl Fn(&Path) -> bool,
) -> Result<(), EvolveError> {
    let changed = worktree.changed_files()?.into_iter();
    let unexpected: Vec<_> = changed
        .filter(|path| !expected(path))
        .map(|path| path.display().to_string())
        .collect();
    if unexpected.is_empty() {
        Ok(())
    } else {
        Err(EvolveError::UnexpectedChanges(unexpected))
    }
}
