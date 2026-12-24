//! Protection du code écrit à la main.

#![allow(clippy::unwrap_used)]

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use imbolo_codegen::{Action, Changes, CodegenError, ConflictReason, LEDGER_PATH};

fn files(entries: &[(&str, &str)]) -> BTreeMap<PathBuf, String> {
    entries
        .iter()
        .map(|(path, text)| (path.into(), (*text).to_owned()))
        .collect()
}

fn generate(root: &Path, entries: &[(&str, &str)]) {
    Changes::compute(root, files(entries))
        .unwrap()
        .apply(root)
        .unwrap();
}

/// Contenu de tous les fichiers, pour prouver qu'un refus n'écrit rien.
fn snapshot(directory: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut found = BTreeMap::new();
    for entry in fs::read_dir(directory).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            found.extend(snapshot(&path));
        } else {
            found.insert(path.clone(), fs::read(path).unwrap());
        }
    }
    found
}

#[test]
fn cree_modifie_puis_supprime() {
    let project = tempfile::tempdir().unwrap();
    let root = project.path();
    generate(root, &[("a/x.rs", "1"), ("y.rs", "1")]);
    let changes = Changes::compute(root, files(&[("a/x.rs", "2"), ("z.rs", "1")])).unwrap();
    let actions: Vec<_> = changes.actions().values().copied().collect();
    assert_eq!(actions, [Action::Update, Action::Delete, Action::Create]);
    changes.apply(root).unwrap();
    assert_eq!(fs::read_to_string(root.join("a/x.rs")).unwrap(), "2");
    assert!(!root.join("y.rs").exists());
    assert!(
        !fs::read_to_string(root.join(LEDGER_PATH))
            .unwrap()
            .contains("y.rs")
    );
}

#[test]
fn regenerer_sans_changement_ne_touche_a_rien() {
    let project = tempfile::tempdir().unwrap();
    generate(project.path(), &[("x.rs", "1")]);
    let modified = |path| {
        fs::metadata(project.path().join(path))
            .unwrap()
            .modified()
            .unwrap()
    };
    let before = (modified("x.rs"), modified(LEDGER_PATH));
    let changes = Changes::compute(project.path(), files(&[("x.rs", "1")])).unwrap();
    assert!(changes.actions().is_empty());
    changes.apply(project.path()).unwrap();
    assert_eq!((modified("x.rs"), modified(LEDGER_PATH)), before);
}

#[test]
fn refuse_tous_les_conflits_sans_rien_ecrire() {
    let project = tempfile::tempdir().unwrap();
    let root = project.path();
    generate(
        root,
        &[("modifie.rs", "1"), ("obsolete.rs", "1"), ("sain.rs", "1")],
    );
    for path in ["modifie.rs", "obsolete.rs", "manuel.rs"] {
        fs::write(root.join(path), "à moi").unwrap();
    }
    let before = snapshot(root);
    let desired = files(&[("manuel.rs", "2"), ("modifie.rs", "2"), ("sain.rs", "2")]);
    let Err(CodegenError::Conflicts(conflicts)) = Changes::compute(root, desired) else {
        panic!("les conflits doivent être refusés");
    };
    let reasons: Vec<_> = conflicts
        .iter()
        .map(|c| (c.path.to_str().unwrap(), c.reason))
        .collect();
    assert_eq!(
        reasons,
        [
            ("manuel.rs", ConflictReason::Manual),
            ("modifie.rs", ConflictReason::Edited),
            ("obsolete.rs", ConflictReason::Edited),
        ]
    );
    assert_eq!(snapshot(root), before);
}

#[test]
fn refuse_un_fichier_manuel_meme_identique() {
    let project = tempfile::tempdir().unwrap();
    fs::write(project.path().join("x.rs"), "1").unwrap();
    let result = Changes::compute(project.path(), files(&[("x.rs", "1")]));
    assert!(matches!(result, Err(CodegenError::Conflicts(_))));
}

#[test]
fn recree_un_fichier_genere_supprime() {
    let project = tempfile::tempdir().unwrap();
    generate(project.path(), &[("x.rs", "1")]);
    fs::remove_file(project.path().join("x.rs")).unwrap();
    generate(project.path(), &[("x.rs", "1")]);
    assert!(project.path().join("x.rs").exists());
}

#[test]
fn reste_dans_le_projet() {
    let project = tempfile::tempdir().unwrap();
    for path in ["../x.rs", "/tmp/x.rs", "a/../../x.rs", "", LEDGER_PATH] {
        let result = Changes::compute(project.path(), files(&[(path, "1")]));
        assert!(matches!(result, Err(CodegenError::UnsafePath(_))), "{path}");
    }
    #[cfg(unix)]
    {
        let outside = tempfile::tempdir().unwrap();
        std::os::unix::fs::symlink(outside.path(), project.path().join("lien")).unwrap();
        let result = Changes::compute(project.path(), files(&[("lien/x.rs", "1")]));
        assert!(matches!(result, Err(CodegenError::UnsafePath(_))));
    }
}

#[test]
fn refuse_un_registre_invalide() {
    let project = tempfile::tempdir().unwrap();
    fs::create_dir(project.path().join(".fw")).unwrap();
    for text in ["[", "", "[files]\nx = 1\n"] {
        fs::write(project.path().join(LEDGER_PATH), text).unwrap();
        let result = Changes::compute(project.path(), BTreeMap::new());
        assert!(matches!(result, Err(CodegenError::Ledger(_))), "{text}");
    }
}
