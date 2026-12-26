//! Choix de l'architecture à la création d'un projet.

#![allow(clippy::unwrap_used)]

mod common;

use std::fs;
use std::path::Path;

use common::{fw, succeeds};
use imbolo_manifest::{CodeStyle, Deployment, Manifest};

fn architecture(parent: &Path, options: &[&str]) -> (CodeStyle, Deployment) {
    let create = [
        &["new", "essai", "--no-git", "--interface", "aucun"],
        options,
    ]
    .concat();
    succeeds(&fw(parent, &create));
    let root = parent.join("essai");
    let text = fs::read_to_string(root.join("fw.toml")).unwrap();
    let architecture = *Manifest::parse(&text).unwrap().architecture();
    fs::remove_dir_all(root).unwrap();
    (architecture.code, architecture.deployment)
}

#[test]
fn recommande_sans_poser_de_question() {
    let parent = tempfile::tempdir().unwrap();
    let choose = |options: &[&str]| architecture(parent.path(), options);
    let modular = Deployment::ModularMonolith;
    assert_eq!(choose(&[]), (CodeStyle::Hexagonal, modular));
    let small = ["--equipe", "seul", "--complexite", "simple"];
    assert_eq!(choose(&small), (CodeStyle::NTiers, Deployment::Monolith));
    // Le choix du développeur l'emporte sur la recommandation.
    let decided = [&small[..], &["--deploiement", "monolithe-modulaire"]].concat();
    assert_eq!(choose(&decided), (CodeStyle::NTiers, modular));
    let events = ["--deploiement", "evenementiel"];
    let expected = (CodeStyle::Hexagonal, Deployment::EventDriven);
    assert_eq!(choose(&events), expected);
}

#[test]
fn refuse_un_deploiement_indisponible_sans_rien_creer() {
    let parent = tempfile::tempdir().unwrap();
    let output = fw(
        parent.path(),
        &["new", "essai", "--deploiement", "microservices"],
    );
    assert_eq!(output.status.code(), Some(2));
    let text = String::from_utf8_lossy(&output.stderr);
    assert!(text.contains("fw evolve"), "{text}");
    assert_eq!(fs::read_dir(parent.path()).unwrap().count(), 0);
}
