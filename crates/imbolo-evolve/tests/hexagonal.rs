//! Correction du code lors du passage du N-tiers à l'hexagonal.

#![allow(clippy::unwrap_used)]

use std::fs;
use std::path::Path;
use std::process::Command;

use imbolo_evolve::{Plan, PlanError, Request};
use imbolo_manifest::Manifest;
use tempfile::TempDir;

const MANIFEST: &str = "[architecture]\ncode = \"n-tiers\" # au choix\ndeploiement = \"monolithe\"\n\n[modules.stock]\n";
const LIBRARY: &str = "//! Module stock.\n\nmod controllers;\nmod models;\nmod repositories;\nmod services;\n\nuse models::article::Article;\n\npub struct Module {\n    pub routes: String,\n}\n\npub fn build() -> Module {\n    let all = services::article::names(&repositories::article::Memory);\n    let first = Article { name: all };\n    Module {\n        routes: controllers::article::show(&first),\n    }\n}\n";
const MODEL: &str =
    "//! Article.\n\n#[derive(Clone)]\npub struct Article {\n    pub name: String,\n}\n";
const SERVICE: &str = "//! Cas d'usage.\n\nuse crate::repositories::article::Articles;\n\n// Commentaire à garder.\npub fn names(articles: &dyn Articles) -> String {\n    let found   = articles.all();\n    let names: Vec<_> = found.iter().map(|a: &crate::models::article::Article| a.name.clone()).collect();\n    format!(\"{}{}\", names.join(\",\"), crate::models::article::Article { name: String::new() }.name)\n}\n";
const STORAGE: &str = "//! Stockage.\n\nuse super::super::models::article;\nuse crate::models::{self, article::Article};\n\n/// Ce que le service attend.\npub trait Articles {\n    /// Tous les articles.\n    fn all(&self) -> Vec<Article>;\n}\n\npub struct Memory;\n\nimpl Articles for Memory {\n    fn all(&self) -> Vec<Article> {\n        vec![article::Article { name: \"a\".into() }, models::article::Article { name: \"b\".into() }]\n    }\n}\n";
const CONTROLLER: &str = "//! Affichage.\n\nuse crate::{models::article::Article, services};\n\npub fn show(article: &Article) -> String {\n    let _ = services::article::names;\n    article.name.clone()\n}\n";

fn project(changes: &[(&str, &str)]) -> TempDir {
    let directory = tempfile::tempdir().unwrap();
    let source = "modules/stock/src";
    let layer = |name: &str| format!("{source}/{name}/mod.rs");
    let mut files = vec![
        ("fw.toml".to_owned(), MANIFEST),
        (
            "Cargo.toml".to_owned(),
            "[workspace.dependencies]\nimbolo-runtime = \"1\"\n",
        ),
        ("app/Cargo.toml".to_owned(), "[package]\nname = \"essai\"\n"),
        (
            "modules/stock/Cargo.toml".to_owned(),
            "[package]\nname = \"stock\"\n",
        ),
        (format!("{source}/lib.rs"), LIBRARY),
        (format!("{source}/models/article.rs"), MODEL),
        (format!("{source}/services/article.rs"), SERVICE),
        (format!("{source}/repositories/article.rs"), STORAGE),
        (format!("{source}/controllers/article.rs"), CONTROLLER),
    ];
    for name in ["models", "services", "repositories", "controllers"] {
        files.push((layer(name), "pub mod article;\n"));
    }
    let changes = changes
        .iter()
        .map(|(path, text)| ((*path).to_owned(), *text));
    for (path, text) in files.into_iter().chain(changes) {
        let path = directory.path().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    let root = directory.path();
    let files = imbolo_codegen::generate(root, &manifest(root)).unwrap();
    let changes = imbolo_codegen::Changes::compute(root, files).unwrap();
    changes.apply(root).unwrap();
    directory
}

fn manifest(root: &Path) -> Manifest {
    Manifest::parse(&fs::read_to_string(root.join("fw.toml")).unwrap()).unwrap()
}

fn plan(root: &Path) -> Result<Plan, PlanError> {
    Plan::compute(root, &manifest(root), &Request::Hexagonal)
}

fn compile(root: &Path) {
    let output = Command::new("rustc")
        .args([
            "--edition=2024",
            "--crate-type=lib",
            "--emit=metadata",
            "--crate-name=stock",
        ])
        .args([
            "-D",
            "warnings",
            "-A",
            "dead_code",
            "modules/stock/src/lib.rs",
        ])
        .current_dir(root)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

fn blocked(changes: &[(&str, &str)]) -> String {
    let project = project(changes);
    match plan(project.path()) {
        Err(error @ PlanError::Blocked(_)) => error.to_string(),
        other => panic!("refus attendu : {other:?}"),
    }
}

#[test]
fn corrige_les_chemins_et_deplace_le_trait() {
    let project = project(&[]);
    let root = project.path();
    compile(root);
    let plan = plan(root).unwrap();
    assert!(root.join("modules/stock/src/models/article.rs").exists());
    assert!(
        plan.manifest
            .to_string()
            .contains("code = \"hexagonal\" # au choix")
    );
    plan.sources.apply(root).unwrap();
    compile(root);

    let read = |path: &str| fs::read_to_string(root.join("modules/stock/src").join(path)).unwrap();
    let service = read("application/article.rs");
    let port = "/// Ce que le service attend.\npub trait Articles {\n    /// Tous les articles.\n    fn all(&self) -> Vec<Article>;\n}\n";
    assert!(service.contains(port), "{service}");
    assert!(
        service.contains("use crate::domain::article::Article;"),
        "{service}"
    );
    // La mise en forme du développeur et ses commentaires restent en place.
    assert!(
        service.contains("// Commentaire à garder.\npub fn names"),
        "{service}"
    );
    assert!(
        service.contains("let found   = articles.all();"),
        "{service}"
    );
    let storage = read("adapters/persistence/article.rs");
    assert!(!storage.contains("trait Articles"), "{storage}");
    assert!(
        storage.contains("use crate::application::article::Articles;"),
        "{storage}"
    );
    assert_eq!(read("domain/article.rs"), MODEL);
    assert!(
        !root
            .join("modules/stock/src/repositories/article.rs")
            .exists()
    );
}

#[test]
fn n_importe_pas_un_type_ecrit_avec_son_chemin() {
    let written = "fn all(&self) -> Vec<crate::models::article::Article>;";
    let storage = STORAGE.replace("fn all(&self) -> Vec<Article>;", written);
    let project = project(&[("modules/stock/src/repositories/article.rs", &storage)]);
    let root = project.path();
    plan(root).unwrap().sources.apply(root).unwrap();
    compile(root);
    let service = root.join("modules/stock/src/application/article.rs");
    let service = fs::read_to_string(service).unwrap();
    assert!(!service.contains("use crate::domain"), "{service}");
}

#[test]
fn refuse_un_service_lie_au_stockage() {
    let service = "use crate::repositories::article::Memory;\n\npub fn names(_: &Memory) {}\n";
    let text = blocked(&[("modules/stock/src/services/article.rs", service)]);
    assert!(
        text.contains("modules/stock/src/services/article.rs:1 "),
        "{text}"
    );
    assert!(text.contains("article::Memory"), "{text}");
}

#[test]
fn refuse_un_trait_lie_a_un_type_du_stockage() {
    let storage = STORAGE.replace(
        "fn all(&self) -> Vec<Article>;",
        "fn all(&self) -> Vec<Article>;\n    fn one(&self) -> Memory;",
    );
    let text = blocked(&[("modules/stock/src/repositories/article.rs", &storage)]);
    assert!(text.contains("utilise Memory"), "{text}");
}

#[test]
fn refuse_un_import_melange() {
    let mixed = "use repositories::article::{Articles, Memory};\n\npub fn both(_: &Memory, _: &dyn Articles) {}\n";
    let library = format!("{LIBRARY}\n{mixed}");
    let text = blocked(&[("modules/stock/src/lib.rs", &library)]);
    let line = LIBRARY.lines().count() + 2;
    assert!(text.contains(&format!("src/lib.rs:{line} ")), "{text}");
}

#[test]
fn n_accepte_que_le_n_tiers() {
    let project = project(&[]);
    let text = MANIFEST.replace("n-tiers", "hexagonal");
    let manifest = Manifest::parse(&text).unwrap();
    let refused = Plan::compute(project.path(), &manifest, &Request::Hexagonal);
    assert!(matches!(refused, Err(PlanError::SameCode(_))));
}
