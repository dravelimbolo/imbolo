//! Retour à l'architecture précédente.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use imbolo_manifest::{FILE_NAME, Manifest};

use crate::apply::{EVOLUTION_TRAILER, ensure_expected};
use crate::git::{Repository, Worktree};
use crate::verify::{evolution_target, verify};
use crate::{EvolveError, PlanError};

const ROLLBACK_TRAILER: &str = "Fw-Rollback";
const LOCK_FILE: &str = "Cargo.lock";

/// Évolution annulée.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RolledBack {
    /// Commit de l'évolution annulée.
    pub evolution: String,
    /// Commit qui l'annule.
    pub commit: String,
}

/// Annule la dernière évolution de la branche courante par un nouveau commit.
///
/// Le travail ajouté depuis est conservé. Les données ne sont pas concernées.
///
/// # Errors
///
/// En cas d'échec ou de conflit, la branche courante ne change pas.
pub fn rollback(root: &Path, progress: &mut dyn FnMut(&str)) -> Result<RolledBack, EvolveError> {
    let repository = Repository::open(root)?;
    repository.ensure_clean()?;
    let (evolution, id) = last_evolution(&repository)?;
    let worktree = repository.worktree()?;
    progress("Annulation de l'évolution puis tests");
    let mut conflicts = worktree.revert(&evolution)?;
    if conflicts == [LOCK_FILE] {
        // Cargo retire lui-même les dépendances devenues inutiles.
        worktree.restore(LOCK_FILE)?;
        conflicts.clear();
    }
    if !conflicts.is_empty() {
        return Err(EvolveError::RollbackConflict(conflicts));
    }
    let commit = finish(&worktree, &id, &evolution_target(root))
        .map_err(|error| EvolveError::FailedAfter(Box::new(error)))?;
    repository.fast_forward(&commit)?;
    Ok(RolledBack { evolution, commit })
}

fn finish(worktree: &Worktree, id: &str, target: &Path) -> Result<String, EvolveError> {
    let root = worktree.path();
    let reverted: BTreeSet<_> = worktree.changed_files()?.into_iter().collect();
    let text = fs::read_to_string(root.join(FILE_NAME)).map_err(EvolveError::io(FILE_NAME))?;
    let manifest = Manifest::parse(&text).map_err(PlanError::from)?;
    verify(root, &manifest, target)?;
    ensure_expected(worktree, |path| {
        path == Path::new(LOCK_FILE) || reverted.contains(path)
    })?;
    worktree.commit(&format!(
        "revert: annuler la dernière évolution d'architecture\n\n{ROLLBACK_TRAILER}: {id}"
    ))
}

/// Dernière évolution qui n'a pas déjà été annulée.
fn last_evolution(repository: &Repository) -> Result<(String, String), EvolveError> {
    let mut cancelled = BTreeSet::new();
    for [commit, evolution, rollback] in repository.trailers(EVOLUTION_TRAILER, ROLLBACK_TRAILER)? {
        if !evolution.is_empty() && !cancelled.contains(&evolution) {
            return Ok((commit, evolution));
        }
        cancelled.insert(rollback);
    }
    Err(EvolveError::NothingToRollBack)
}
