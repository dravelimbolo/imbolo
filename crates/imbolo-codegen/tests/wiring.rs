//! Câblage calculé avant le déplacement des fichiers d'une ressource.

#![allow(clippy::unwrap_used)]

use std::fs;
use std::path::Path;

use imbolo_manifest::Manifest;

const FILES: [(&str, &str); 8] = [
    ("interface/src/dashboard.rs", "//! Tableau de bord.\n"),
    (
        "Cargo.toml",
        "[workspace.dependencies]\nimbolo-runtime = \"1\"\n",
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
        "modules/stock/src/demo.rs",
        "pub async fn create(database: DatabaseConnection, events: Events) -> Result<bool> {}\n",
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
        let files = imbolo_codegen::generate(root, &Manifest::parse(&manifest).unwrap()).unwrap();
        let resources = &files[Path::new("modules/stock/src/resources.rs")];
        let compact: String = resources.split_whitespace().collect();
        let repository = format!("{storage}::article::repository(database.clone(),events.clone()");
        assert!(compact.contains(&repository), "{code} : {resources}");
        let pages = format!("{http}::article_pages::routes(article)");
        assert!(compact.contains(&pages), "{code} : {resources}");
        let migrate: String = files[Path::new("generated/migrate/src/main.rs")]
            .split_whitespace()
            .collect();
        let demo = "stock::demo::create(database,imbolo_data::events::Events::new(";
        assert!(migrate.contains(demo), "{migrate}");
        let wiring = &files[Path::new("generated/wiring/src/lib.rs")];
        assert!(wiring.contains("api: \"/stock/articles\""), "{wiring}");
        let menu = &files[Path::new("interface/templates/generated/navigation.html")];
        assert!(menu.contains("href=\"/stock/pages/articles\""), "{menu}");
    }
}

#[test]
fn inclut_seulement_les_traductions_presentes() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path();
    let translations = [
        ("traductions/en.toml", ""),
        ("modules/stock/traductions/en.toml", ""),
        // Langue que le projet ne déclare pas.
        ("modules/stock/traductions/de.toml", ""),
    ];
    for (path, text) in FILES.into_iter().chain(translations) {
        let path = root.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    let wiring = |languages: &str| {
        let manifest = format!(
            "{languages}\n[architecture]\ncode = \"n-tiers\"\ndeploiement = \"evenementiel\"\n[modules.stock]\ndatabase = \"sqlite\"\nresources = [\"article\"]\n"
        );
        let files = imbolo_codegen::generate(root, &Manifest::parse(&manifest).unwrap()).unwrap();
        files[Path::new("generated/wiring/src/lib.rs")].clone()
    };
    let text = wiring("langues = [\"fr\", \"en\"]");
    let included: Vec<_> = text.split("include_str!(\"").skip(1).collect();
    let included: Vec<_> = included
        .iter()
        .filter_map(|t| t.split('"').next())
        .collect();
    let (project, module) = (translations[0].0, translations[1].0);
    let expected = [project, module].map(|path| format!("../../../{path}"));
    assert_eq!(included, expected, "{text}");
    let text = wiring("");
    assert!(text.contains("languages: None"), "{text}");
}

/// Un projet créé avant le journal garde un contrat à une seule fonction, et compile encore.
#[test]
fn branche_le_journal_si_le_contrat_le_recoit() {
    let identity = "async fn authenticate(&self, token: String) -> Result<Identity>;";
    let note = "async fn note(&self, author: i64, deed: Deed) -> Result<()>;";
    for (functions, expected) in [(identity.to_owned(), 0), (format!("{identity} {note}"), 1)] {
        let directory = tempfile::tempdir().unwrap();
        let contract = format!("pub trait Auth {{ {functions} }}\n");
        let files = [
            (
                "modules/auth/src/lib.rs",
                "pub fn build(database: DatabaseConnection) -> Module {}\n",
            ),
            ("modules/auth/Cargo.toml", ""),
            ("contracts/auth/src/lib.rs", contract.as_str()),
        ];
        for (path, text) in FILES.into_iter().chain(files) {
            let path = directory.path().join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
        let manifest = "[architecture]\ncode = \"n-tiers\"\ndeploiement = \"evenementiel\"\n[modules.auth]\ndatabase = \"sqlite\"\n";
        let manifest = Manifest::parse(manifest).unwrap();
        let files = imbolo_codegen::generate(directory.path(), &manifest).unwrap();
        let wiring = &files[Path::new("generated/wiring/src/lib.rs")];
        assert_eq!(
            wiring.matches(".with_journal(").count(),
            expected,
            "{wiring}"
        );
    }
}

#[test]
fn propose_les_droits_exiges_par_les_modules() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path();
    let auth = "mod permissions;\npub fn build(database: DatabaseConnection) -> Module {}\n";
    let contract =
        "pub trait Auth { async fn authenticate(&self, token: String) -> Result<Identity>; }\n";
    let article = "pub const PATH: &str = \"/articles\";\nconst READ: Access = Access::Permission(\"stock.articles.voir\");\nconst CREATE: Access = Access::Permission(\"stock.articles.ajouter\");\n";
    let export = "fn routes() { Routes::new().get(\"/\", Access::Permission(\"stock.exports.lancer\"), run); }\n";
    let files = [
        ("modules/auth/src/lib.rs", auth),
        ("modules/auth/Cargo.toml", ""),
        ("contracts/auth/src/lib.rs", contract),
        ("modules/stock/src/controllers/article.rs", article),
        ("modules/stock/src/controllers/export.rs", export),
    ];
    for (path, text) in FILES.into_iter().chain(files) {
        let path = root.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    let manifest = "[architecture]\ncode = \"n-tiers\"\ndeploiement = \"evenementiel\"\n[interface]\nclients = [\"serveur\"]\n[modules.auth]\ndatabase = \"sqlite\"\n[modules.stock]\ndatabase = \"sqlite\"\nresources = [\"article\"]\n";
    let generate = || imbolo_codegen::generate(root, &Manifest::parse(manifest).unwrap());
    let files = generate().unwrap();
    let list: String = files[Path::new("modules/auth/src/permissions.rs")]
        .split_whitespace()
        .collect();
    for expected in [
        "title:\"Articles\",permissions:&[\"stock.articles.voir\",\"stock.articles.ajouter\"]",
        "title:\"Exports\",permissions:&[\"stock.exports.lancer\"]",
    ] {
        assert!(list.contains(expected), "{list}");
    }
    let menu = &files[Path::new("interface/templates/generated/navigation.html")];
    assert!(
        menu.contains("{% if frame.can(\"stock.articles.voir\") %}"),
        "{menu}"
    );

    fs::write(
        root.join("modules/stock/src/controllers/export.rs"),
        export.replace("lancer", "Lancer tout"),
    )
    .unwrap();
    let error = generate().unwrap_err().to_string();
    assert!(error.contains("Lancer tout"), "{error}");
}

#[test]
fn n_importe_rien_d_inutile_pour_un_tableau_de_bord_vide() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path();
    for (path, text) in FILES {
        let path = root.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    for (resources, is_imported) in [("", false), ("resources = [\"article\"]\n", true)] {
        let manifest = format!(
            "[architecture]\ncode = \"n-tiers\"\ndeploiement = \"evenementiel\"\n[interface]\nclients = [\"serveur\"]\n[modules.stock]\ndatabase = \"sqlite\"\n{resources}"
        );
        let files = imbolo_codegen::generate(root, &Manifest::parse(&manifest).unwrap()).unwrap();
        let wiring = &files[Path::new("generated/wiring/src/lib.rs")];
        assert!(wiring.contains("page::Site;"), "{wiring}");
        assert_eq!(wiring.contains("page::Entry;"), is_imported, "{wiring}");
    }
}
