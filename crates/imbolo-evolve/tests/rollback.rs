//! Retour arrière après une évolution fusionnée.

#![allow(clippy::unwrap_used)]

mod common;

use std::fs;

use common::{Build, Project, request};
use imbolo_evolve::{EvolveError, RolledBack};

fn evolve(project: &Project) {
    let _build = Build::reserve(project);
    let request = request("commandes", &["passer_commande"]);
    let manifest = project.manifest();
    let applied = imbolo_evolve::apply(project.root(), &manifest, &request, &mut |_| {}).unwrap();
    project.git(&["merge", "--quiet", "--ff-only", &applied.branch]);
    project.git(&["branch", "--quiet", "--delete", &applied.branch]);
}

fn rollback(project: &Project) -> Result<RolledBack, EvolveError> {
    let _build = Build::reserve(project);
    imbolo_evolve::rollback(project.root(), &mut |_| {})
}

#[test]
fn retrouve_le_code_d_origine_et_garde_le_travail_ajoute() {
    let project = Project::with_git();
    let mut expected = project.snapshot();
    evolve(&project);
    assert_ne!(project.snapshot(), expected);

    // Un rebase change les identifiants des commits : le retour doit rester possible.
    project.git(&[
        "commit",
        "--quiet",
        "--amend",
        "--no-edit",
        "--date",
        "2020-01-01T00:00:00Z",
    ]);
    let note = project.root().join("modules/commandes/NOTES.md");
    fs::write(&note, "ajouté après l'évolution").unwrap();
    project.commit("travail suivant");
    expected.insert(note.clone(), fs::read(&note).unwrap());

    rollback(&project).unwrap();
    assert_eq!(project.snapshot(), expected);
    project.assert_untouched();
    assert!(matches!(
        rollback(&project),
        Err(EvolveError::NothingToRollBack)
    ));
}

#[test]
fn refuse_de_perdre_un_travail_en_conflit() {
    let project = Project::with_git();
    assert!(matches!(
        rollback(&project),
        Err(EvolveError::NothingToRollBack)
    ));
    evolve(&project);
    project.edit(
        "fw.toml",
        "execution = \"service\"",
        "execution = \"service\" # important",
    );
    project.commit("commentaire");
    let before = project.snapshot();
    let error = rollback(&project).unwrap_err();
    assert!(
        matches!(&error, EvolveError::RollbackConflict(files) if files == &["fw.toml"]),
        "{error}"
    );
    assert_eq!(project.snapshot(), before);
    project.assert_untouched();
}
