//! Câblage calculé avant le déplacement des fichiers d'une ressource.

#![allow(clippy::unwrap_used)]

use std::fs;
use std::path::Path;

use fw_manifest::Manifest;

const FILES: [(&str, &str); 7] = [
    ("interface/src/dashboard.rs", "//! Tableau de bord.\n"),
    (
        "Cargo.toml",
        "[workspace.dependencies]\nfw-runtime = \"1\"\n",
    ),
    ("app/Cargo.toml", "[package]\nname = \"essai\"\n"),
    (
        "modules/stock/src/lib.rs",
        "pub fn build(database: DatabaseConnection, events: Events) -> Module {}\npub fn migrations() {}\n",
    ),
    (
        "modules/stock/src/repositories/article.rs",
        "pub fn repository(database: DatabaseConnection, events: Events) {}\n",
    ),
    (
        "modules/stock/src/controllers/article.rs",
        "pub const PATH: &str = \"/articles\";\nconst READ: Access = Access::Public;\n",
    ),
    (
        "modules/stock/src/controllers/article_pages.rs",
        "pub const PATH: &str = \"/pages/articles\";\npub const TITLE: &str = \"Articles\";\n",
    ),
];

#[test]
fn garde_les_evenements_et_les_pages_d_un_code_a_deplacer() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path();
    for (path, text) in FILES {
        let path = root.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    for (code, storage, http) in [
        ("n-tiers", "repositories", "controllers"),
        ("hexagonal", "adapters::persistence", "adapters::http"),
    ] {
        let manifest = format!(
            "[architecture]\ncode = \"{code}\"\ndeploiement = \"evenementiel\"\n[interface]\nclients = [\"serveur\"]\n[modules.stock]\ndatabase = \"sqlite\"\nresources = [\"article\"]\n"
        );
        let files = fw_codegen::generate(root, &Manifest::parse(&manifest).unwrap()).unwrap();
        let resources = &files[Path::new("modules/stock/src/resources.rs")];
        let compact: String = resources.split_whitespace().collect();
        let repository = format!("{storage}::article::repository(database.clone(),events.clone()");
        assert!(compact.contains(&repository), "{code} : {resources}");
        let pages = format!("{http}::article_pages::routes(article)");
        assert!(compact.contains(&pages), "{code} : {resources}");
        let wiring = &files[Path::new("generated/wiring/src/lib.rs")];
        assert!(wiring.contains("api: \"/stock/articles\""), "{wiring}");
        let menu = &files[Path::new("interface/templates/generated/navigation.html")];
        assert!(menu.contains("href=\"/stock/pages/articles\""), "{menu}");
    }
}
