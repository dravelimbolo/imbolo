//! `fw generate resource --database mongodb` à côté de comptes en SQL.

#![allow(clippy::unwrap_used)]

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use common::{command, fw, snapshot, succeeds};

/// Chaque type et chaque attribut que ce stockage accepte.
const MEMBER: &str = "Membre nom:text,min=2,max=80 courriel:email,unique adresse:slug?,unique teinte:color,default=#0f5c4a texte:longtext? note:int,min=1,max=5 age:int? statut:choice=actif/en_attente niveau:choice=debutant/expert? ville:text,index accepte:bool tarif:decimal,min=0 poids:decimal?,scale=3 naissance:date? ouverture:time depart:time? inscrit:datetime vu:datetime? --module annuaire";
/// Aucun texte, aucun filtre, aucun index.
const MEASURE: &str = "Mesure valeur:int --module annuaire --public";

fn words(text: &str) -> Vec<&str> {
    text.split(' ').collect()
}

fn project(parent: &Path, code: &str, database: &str) -> PathBuf {
    let new = format!("new {database} --no-git --code {code} --interface serveur");
    succeeds(&fw(parent, &words(&new)));
    let root = parent.join(database);
    for resource in [
        format!("{MEMBER} --database {database}"),
        MEASURE.to_owned(),
    ] {
        succeeds(&fw(
            &root,
            &[&["generate", "resource"], &words(&resource)[..]].concat(),
        ));
    }
    root
}

/// Le choix de la base ne change que le stockage.
#[test]
fn seul_le_stockage_depend_de_la_base() {
    let parent = tempfile::tempdir().unwrap();
    let documents = project(parent.path(), "n-tiers", "mongodb");
    let tables = project(parent.path(), "n-tiers", "sqlite");
    for path in [
        "modules/annuaire/src/models/membre.rs",
        "modules/annuaire/src/services/membre.rs",
        "modules/annuaire/src/controllers/membre.rs",
        "modules/annuaire/src/controllers/membre_pages.rs",
        "modules/annuaire/templates/membre/liste.html",
        "app/tests/annuaire_membres.rs",
        "interface/src/administration.rs",
    ] {
        let read = |root: &Path| fs::read_to_string(root.join(path)).unwrap();
        assert_eq!(read(&documents), read(&tables), "{path}");
    }
    let storage = "modules/annuaire/src/repositories/membre.rs";
    let storage = fs::read_to_string(documents.join(storage)).unwrap();
    assert!(!storage.contains("sea_orm"), "{storage}");
    let cargo = fs::read_to_string(tables.join("generated/wiring/Cargo.toml")).unwrap();
    assert!(!cargo.contains("mongodb"), "{cargo}");
}

#[test]
fn un_refus_ne_laisse_aucune_trace() {
    let parent = tempfile::tempdir().unwrap();
    let root = project(parent.path(), "hexagonal", "mongodb");
    for (arguments, expected) in [
        (
            "resource Carte membre:Membre rang:int",
            "lien « membre_id »",
        ),
        (
            "resource Carte nom:text membres:Membre,many",
            "lien « membres_ids »",
        ),
        (
            "resource Carte nom:text photo:file?",
            "fichier joint « photo »",
        ),
        (
            "resource Carte nom:text --database sqlite",
            "déjà dans MongoDB",
        ),
        ("demo annuaire", "base SQL"),
    ] {
        let arguments = if arguments.starts_with("demo") {
            format!("generate {arguments}")
        } else {
            format!("generate {arguments} --module annuaire")
        };
        let before = snapshot(&root);
        let output = fw(&root, &words(&arguments));
        assert_eq!(output.status.code(), Some(2), "{arguments} {output:?}");
        let text = String::from_utf8_lossy(&output.stderr);
        assert!(text.contains(expected), "{arguments} {text}");
        assert_eq!(snapshot(&root), before, "{arguments}");
    }
}

#[test]
fn le_crud_fonctionne_sur_mongodb() {
    let Ok(url) = std::env::var("FW_TEST_MONGODB_URL") else {
        assert!(
            std::env::var_os("FW_TEST_ALL_DATABASES").is_none(),
            "FW_TEST_MONGODB_URL est obligatoire"
        );
        return;
    };
    for code in ["n-tiers", "hexagonal"] {
        let parent = tempfile::tempdir().unwrap();
        let root = project(parent.path(), code, "mongodb");
        let run = |program: &str, arguments: &str| {
            let mut command = command(program, &root, &words(arguments));
            let output = command.env("FW_ANNUAIRE_DATABASE_URL", &url).output();
            let output = output.unwrap();
            succeeds(&output);
            String::from_utf8(output.stdout).unwrap()
        };
        let fw = env!("CARGO_BIN_EXE_fw");
        run("cargo", "fmt --all --check");
        run(
            "cargo",
            "clippy --quiet --workspace --all-targets -- -D warnings",
        );
        run(fw, "check --only architecture");
        run(fw, "migrate");
        run(fw, "check --only tests");
        let down = run(fw, "migrate down --module annuaire --steps 2 --yes");
        assert!(down.contains("en attente"), "{down}");
        let up = run(fw, "migrate");
        assert!(up.contains("annuaire : 2 migration(s)"), "{up}");
        run(fw, "migrate down --module annuaire --steps 2 --yes");
    }
}
