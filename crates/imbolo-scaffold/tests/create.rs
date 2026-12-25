//! Création d'un projet dans un dossier temporaire.

#![allow(clippy::unwrap_used)]

use std::fs;
use std::path::Path;
use std::process::Command;

use imbolo_manifest::{
    CodeStyle, Database, Deployment, InterfaceKind, Manifest, TemplateSyntax, Theme,
};
use imbolo_scaffold::{Options, RuntimeSource, ScaffoldError, create, validate_name};

fn options(name: &str) -> Options {
    let runtime = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    Options {
        name: name.to_owned(),
        code: CodeStyle::Hexagonal,
        deployment: Deployment::ModularMonolith,
        database: Database::Postgres,
        interface: None,
        has_accounts: true,
        theme: Theme::default(),
        syntax: TemplateSyntax::default(),
        runtime: RuntimeSource::Path(runtime.canonicalize().unwrap()),
    }
}

#[test]
fn le_projet_compile_et_ses_tests_passent() {
    compiles("projet", None, Database::Postgres);
}

#[test]
fn le_projet_avec_des_pages_compile_et_ses_tests_passent() {
    // Les tests des comptes ouvrent leur base : seule SQLite ne demande aucun serveur.
    compiles("pages", Some(InterfaceKind::Server), Database::Sqlite);
}

fn compiles(target: &str, interface: Option<InterfaceKind>, database: Database) {
    let parent = tempfile::tempdir().unwrap();
    let root = parent.path().join("ma-boutique");
    fs::create_dir(&root).unwrap();
    let options = Options {
        interface,
        database,
        ..options("ma-boutique")
    };
    create(&root, &options).unwrap();
    assert_eq!(fs::read_dir(parent.path()).unwrap().count(), 1);
    let manifest = Manifest::parse(&fs::read_to_string(root.join("fw.toml")).unwrap()).unwrap();
    assert_eq!(manifest.defaults().database, Some(database));

    let cargo = |arguments: &[&str]| {
        let output = Command::new("cargo")
            .args(arguments)
            .current_dir(&root)
            .env(
                "CARGO_TARGET_DIR",
                Path::new(env!("CARGO_TARGET_TMPDIR")).join(target),
            )
            .env_remove("BASE_URL")
            .output()
            .unwrap();
        let text = String::from_utf8_lossy(&output.stderr).into_owned();
        assert!(output.status.success(), "{arguments:?}\n{text}");
        String::from_utf8_lossy(&output.stdout).into_owned()
    };
    cargo(&["fmt", "--all", "--check"]);
    let report = cargo(&["test", "--workspace"]);
    assert!(report.contains("l_application_repond ... ok"), "{report}");
    cargo(&[
        "clippy",
        "--workspace",
        "--all-targets",
        "--",
        "-D",
        "warnings",
    ]);
}

#[test]
fn ne_remplace_jamais_un_dossier_occupe() {
    let parent = tempfile::tempdir().unwrap();
    let root = parent.path().join("projet");
    fs::create_dir(&root).unwrap();
    fs::write(root.join("important.txt"), "à moi").unwrap();
    let result = create(&root, &options("projet"));
    assert!(matches!(result, Err(ScaffoldError::Occupied(_))));
    assert_eq!(fs::read_dir(&root).unwrap().count(), 1);

    let file = parent.path().join("fichier");
    fs::write(&file, "à moi").unwrap();
    assert!(create(&file, &options("fichier")).is_err());
    assert_eq!(fs::read_to_string(file).unwrap(), "à moi");
    assert_eq!(fs::read_dir(parent.path()).unwrap().count(), 2);
}

#[test]
fn refuse_un_nom_inutilisable() {
    for name in ["ma-boutique", "b2"] {
        assert_eq!(validate_name(name), Ok(()), "{name}");
    }
    for name in [
        "",
        "Boutique",
        "2b",
        "a_b",
        "../x",
        "a--b",
        "a-",
        "test",
        "x-service",
        "é",
    ] {
        assert!(validate_name(name).is_err(), "{name}");
        let parent = tempfile::tempdir().unwrap();
        assert!(create(&parent.path().join("x"), &options(name)).is_err());
        assert_eq!(fs::read_dir(parent.path()).unwrap().count(), 0);
    }
}
