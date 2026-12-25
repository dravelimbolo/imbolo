//! Tests du binaire `fw`, exécuté comme par un utilisateur.

use std::process::Command;

#[path = "../src/brand.rs"]
mod brand;

fn fw(arguments: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_fw"))
        .args(arguments)
        .output()
        .expect("le binaire fw doit pouvoir démarrer")
}

#[test]
fn affiche_sa_version() {
    let output = fw(&["--version"]);
    assert!(output.status.success());
    let expected = format!("fw {}\n", env!("CARGO_PKG_VERSION"));
    assert_eq!(String::from_utf8_lossy(&output.stdout), expected);
}

#[test]
fn affiche_le_nom_du_framework_dans_l_aide() {
    let output = fw(&["--help"]);
    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).contains(brand::FRAMEWORK_NAME));
}

#[test]
fn refuse_une_commande_inconnue() {
    assert!(!fw(&["inconnue"]).status.success());
}

const EXAMPLE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/boutique");

#[test]
fn check_accepte_l_application_temoin_depuis_un_sous_dossier() {
    let output = Command::new(env!("CARGO_BIN_EXE_fw"))
        .args(["check", "--only", "architecture"])
        .current_dir(format!("{EXAMPLE}/modules/commandes"))
        .output()
        .expect("le binaire fw doit pouvoir démarrer");
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert!(String::from_utf8_lossy(&output.stdout).contains("réussi"));
}

#[test]
fn check_echoue_en_montrant_le_fichier_et_la_ligne() {
    let project = tempfile::tempdir().expect("dossier temporaire");
    let source = project.path().join("modules/a/src/domain");
    std::fs::create_dir_all(&source).expect("création du module");
    let write = |path: &str, text: &str| {
        std::fs::write(project.path().join(path), text).expect("écriture du projet");
    };
    write(
        "fw.toml",
        "[architecture]\ncode = \"hexagonal\"\ndeploiement = \"monolithe\"\n[modules.a]\n",
    );
    write("modules/a/Cargo.toml", "");
    write("modules/a/src/domain/mod.rs", "\nuse axum::Router;\n");
    let output = fw(&[
        "check",
        "--only",
        "architecture",
        "--project",
        &project.path().display().to_string(),
    ]);
    assert_eq!(output.status.code(), Some(1));
    let errors = String::from_utf8_lossy(&output.stderr);
    assert!(
        errors.contains("modules/a/src/domain/mod.rs:2 :"),
        "{errors}"
    );
}

#[test]
fn check_explique_l_absence_de_projet() {
    let empty = tempfile::tempdir().expect("dossier temporaire");
    let output = fw(&["check", "--project", &empty.path().display().to_string()]);
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("fw.toml"));
}

#[test]
fn new_cree_un_projet_conforme_sans_poser_de_question() {
    let parent = tempfile::tempdir().expect("dossier temporaire");
    let run = |arguments: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_fw"))
            .args(arguments)
            .current_dir(parent.path())
            .stdin(std::process::Stdio::null())
            .output()
            .expect("le binaire fw doit pouvoir démarrer")
    };
    let output = run(&[
        "new",
        "essai",
        "--database",
        "mysql",
        "--interface",
        "aucun",
    ]);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert!(parent.path().join("essai/.git").is_dir());
    assert_eq!(
        run(&["check", "--only", "architecture", "--project", "essai"])
            .status
            .code(),
        Some(0)
    );
    assert_eq!(
        run(&["new", "essai"]).status.code(),
        Some(2),
        "un projet existant est refusé"
    );
    assert_eq!(
        run(&["new"]).status.code(),
        Some(2),
        "le nom est obligatoire sans terminal"
    );
}

#[test]
fn explain_presente_une_architecture_et_ses_limites() {
    let output = fw(&["explain", "microservices"]);
    assert!(output.status.success());
    let text = String::from_utf8_lossy(&output.stdout);
    for expected in ["Avantages", "Contraintes", "Évolutions", "fw evolve"] {
        assert!(text.contains(expected), "{text}");
    }
    let unknown = fw(&["explain", "inconnue"]);
    assert_eq!(unknown.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&unknown.stderr).contains("monolithe-modulaire"));
}
