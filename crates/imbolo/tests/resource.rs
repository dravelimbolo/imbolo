//! `fw generate resource` sur un projet neuf, avec chaque base disponible.

#![allow(clippy::unwrap_used)]

mod common;

use std::fs;
use std::path::Path;
use std::process::Command;
use std::sync::{Mutex, MutexGuard, PoisonError};

use common::{command, fw, snapshot, succeeds};
use imbolo_evolve::{Plan, Request};
use imbolo_manifest::Manifest;

/// Ce que voit un client de l'API : ses tests et sa documentation.
#[derive(PartialEq)]
struct Api {
    test: String,
    documentation: String,
}

/// Commandes lancées avec les adresses des bases.
struct Runner {
    /// Adresse du serveur, inutile pour SQLite.
    url: Option<String>,
}

impl Runner {
    fn command(&self, program: &str, directory: &Path, arguments: &[&str]) -> Command {
        let mut command = command(program, directory, arguments);
        for variable in ["FW_AUTH_DATABASE_URL", "FW_CATALOGUE_DATABASE_URL"] {
            command.envs(self.url.iter().map(|url| (variable, url)));
        }
        command
    }

    fn run(&self, program: &str, directory: &Path, arguments: &[&str]) {
        let mut command = self.command(program, directory, arguments);
        succeeds(&command.output().unwrap());
    }

    fn fw(&self, directory: &Path, arguments: &[&str]) {
        self.run(env!("CARGO_BIN_EXE_fw"), directory, arguments);
    }

    /// Contrôle un projet et rend ce que voit un client.
    fn verify(&self, root: &Path) -> Api {
        self.run("cargo", root, &["fmt", "--all", "--check"]);
        let lint = "clippy --quiet --workspace --all-targets -- -D warnings";
        self.run("cargo", root, &lint.split(' ').collect::<Vec<_>>());
        self.fw(root, &["check", "--only", "tests"]);
        self.fw(root, &["check", "--only", "architecture"]);
        self.fw(root, &["openapi", "--output", "openapi.json"]);
        let read = |path: &str| fs::read_to_string(root.join(path)).unwrap();
        Api {
            test: read("app/tests/catalogue_produits.rs"),
            documentation: read("openapi.json"),
        }
    }
}

/// Une donnée malveillante enregistrée reste du texte dans chaque page.
const PROTECTION: &str = r##"//! Protection des pages.
mod support;
use serde_json::json;
use support::App;

#[tokio::test]
async fn une_donnee_ne_devient_pas_du_code() {
    let mut app = App::start();
    app.login_as_administrator().await;
    let name = "\"><script>alert(1)</script>{{ 1 }}";
    let product =
        json!({ "nom": name, "prix": 3, "actif": true, "sortie": "2026-07-14T07:30:07Z" });
    let (status, product) = app.post("/api/v1/catalogue/produits", product).await;
    assert_eq!(status, 201);
    let pages = "/catalogue/pages/produits";
    let page = format!("{pages}/{}", product["id"]);
    let removal = format!("{page}/suppression");
    // Les autres tests du projet laissent des produits dans la même base.
    let (_, all) = app.get("/api/v1/catalogue/produits?size=100").await;
    let mut all = all.as_array().unwrap().iter();
    let position = all.position(|item| item["id"] == product["id"]).unwrap();
    let pages = format!("{pages}?page={}", position / 20);
    let sheet = format!("{page}/fiche");
    for path in [&pages, &page, &sheet, &removal] {
        let body = app.page(path).await.body;
        assert!(body.contains("&#60;script&#62;alert(1)"), "{path} : {body}");
        assert!(!body.contains("<script>alert"), "{path} : {body}");
    }
    let list = app.page(&pages).await.body;
    assert!(list.contains("Oui"), "{list}");
    assert!(list.contains("Non renseigné"), "{list}");

    // Le nombre de pages suit la recherche, et ses liens la gardent.
    for number in 0..21 {
        let name = format!("lot & {number}");
        let product = json!({ "nom": name, "prix": number, "actif": number > 0 });
        assert_eq!(app.post("/api/v1/catalogue/produits", product).await.0, 201);
    }
    let found = "/catalogue/pages/produits?search=LOT+%26&sort=-prix";
    let first = app.page(found).await.body;
    assert!(first.contains("page 1 sur 2"), "{first}");
    let next = "?search=LOT+%26&#38;sort=-prix&#38;page=1";
    assert!(first.contains(next), "{first}");
    let last = app.page(&format!("{found}&page=1")).await.body;
    assert!(last.contains("lot &#38; 0<"), "{last}");
    assert!(!last.contains("lot &#38; 1<"), "{last}");
    let active = app.page(&format!("{found}&actif=true")).await.body;
    assert!(active.contains("page 1 sur 1"), "{active}");

    // L'heure suit le fuseau de fw.toml, et une modification sans rapport la conserve.
    assert!(list.contains("14/07/2026 09:30"), "{list}");
    let form = app.page(&page).await.body;
    assert!(form.contains("value=\"2026-07-14T09:30:07\""), "{form}");
    let fields = [
        ("nom", "a"),
        ("prix", "3"),
        ("sortie", "2026-07-14T09:30:07"),
    ];
    assert_eq!(app.submit(&page, &fields).await.status, 303);
    let (_, kept) = app
        .get(&format!("/api/v1/catalogue/produits/{}", product["id"]))
        .await;
    assert_eq!(kept["sortie"], product["sortie"]);
    let fields = [("nom", "a"), ("prix", "3"), ("sortie", "2026-03-29T02:30")];
    let refused = app.submit(&page, &fields).await;
    assert_eq!(refused.status, 422);
    assert!(
        refused.body.contains("changement d&#39;heure"),
        "{}",
        refused.body
    );
}
"##;

/// `fw check` adresse tous les tests à une seule application, parfois en rafale.
const BURST: &str = r#"//! Rafale de demandes.
mod support;
use support::App;

#[tokio::test]
async fn accepte_le_rythme_des_tests() {
    // Sans cette adresse, chaque test a sa propre application.
    if std::env::var_os("BASE_URL").is_none() {
        return;
    }
    let app = App::start();
    for _ in 0..300 {
        assert_eq!(app.get("/api/v1/catalogue/ligne_tarifs").await.0, 200);
    }
}

#[tokio::test]
async fn accepte_de_nombreuses_connexions() {
    if std::env::var_os("BASE_URL").is_none() {
        return;
    }
    let mut app = App::start();
    for _ in 0..25 {
        assert_eq!(app.login(&App::unique_email(), "inconnu").await, 401);
    }
}
"#;

/// Chaque type et chaque attribut.
const FULL: &str = "Fiche nom:text,min=2,max=80 courriel:email,unique adresse:slug,unique telephone:phone? site:url? teinte:color,default=#0f5c4a fond:color? texte:longtext? note:int,min=1,max=5,default=3 age:int?,min=18 points:int,max=100 statut:choice=actif/en_attente,default=en_attente niveau:choice=debutant/expert? numero:int,unique ville:text,index accepte:bool,default=true tarif:decimal,min=0,default=9.90 poids:decimal?,scale=3 ouverture:time,default=08:30 depart:time? --hint ville=Commune";

fn scenario(code: &str, database: &str, interface: &[&str], url: Option<String>) -> Api {
    let runner = Runner { url };
    let parent = tempfile::tempdir().unwrap();
    let options = [
        "--no-git",
        "--no-auth",
        "--database",
        database,
        "--code",
        code,
    ];
    let options = [&options[..], &["--interface"], interface].concat();
    let create = [&["new", "essai"][..], &options].concat();
    runner.fw(parent.path(), &create);
    let root = parent.path().join("essai");
    runner.fw(&root, &["add", "auth"]);
    for resource in [
        "Produit nom:text prix:int actif:bool note:text? sortie:datetime?",
        "LigneTarif code:text remise:int? jour:date debut:datetime fin:date? --public --label LigneTarif=Barème --label remise=Réduction --label fin=Jusqu'au",
        // Avant ses cibles dans l'ordre alphabétique, avec deux liens vers la même.
        "Article titre:text produit:Produit remplace:Produit? tarif:LigneTarif? photo:file?",
        "Avis note:int article:Article --plural avis",
        FULL,
        // Une seule carte par fiche, et des valeurs uniques courtes.
        "Carte fiche:Fiche,unique code:text,max=4,unique rang:int?,unique",
        "Etiquette nom:text",
        // Deux listes vers la même ressource, à côté d'un lien simple.
        "Guide titre:text etiquettes:Etiquette,many produit:Produit relues:Etiquette,many --label etiquettes=Étiquettes",
        "Dossier nom:text guides:Guide,many",
        // Rien que des liens.
        "Classement article:Article produit:Produit?",
    ] {
        let words = ["generate", "resource"]
            .into_iter()
            .chain(resource.split(' '));
        let words = words.chain(["--module", "catalogue"]);
        runner.fw(&root, &words.collect::<Vec<_>>());
    }

    if interface.contains(&"serveur") {
        let path = root.join("fw.toml");
        let manifest = fs::read_to_string(&path).unwrap();
        let zoned = manifest.replacen("[interface]", "[interface]\nfuseau = \"Europe/Paris\"", 1);
        assert_ne!(zoned, manifest);
        fs::write(path, zoned).unwrap();
        runner.fw(&root, &["generate", "wiring"]);
    }

    add_examples(&runner, &root);
    fs::write(root.join("app/tests/rafale.rs"), BURST).unwrap();
    let api = runner.verify(&root);
    if interface.contains(&"serveur") {
        fs::write(root.join("app/tests/protection.rs"), PROTECTION).unwrap();
    }
    runner.run("cargo", &root, &["test", "--quiet", "--workspace"]);
    if code == "n-tiers" {
        become_hexagonal(&root);
        assert!(
            root.join("modules/catalogue/src/domain/produit.rs")
                .is_file()
        );
        assert!(api == runner.verify(&root), "l'évolution change l'API");
    }
    api
}

/// Les exemples s'ajoutent une seule fois, après les migrations. Les tests passent ensuite avec eux.
fn add_examples(runner: &Runner, root: &Path) {
    let demo = |arguments: &[&str]| {
        let mut command = runner.command(env!("CARGO_BIN_EXE_fw"), root, arguments);
        let output = command.output().unwrap();
        let text = [output.stdout, output.stderr].concat();
        (output.status.code(), String::from_utf8(text).unwrap())
    };
    let add = ["demo", "--yes"];
    let (code, text) = demo(&["generate", "demo", "catalogue"]);
    assert_eq!(code, Some(0), "{text}");
    for (arguments, code, expected) in [
        (&add[..1], 2, "--yes"),
        (&add, 1, "migrations sont en attente"),
        (&["migrate"], 0, "catalogue"),
        (&add, 0, "catalogue : exemples ajoutés"),
        (&add, 0, "catalogue : contient déjà des données"),
        (&["demo", "--yes", "--module", "auth"], 1, "aucun exemple"),
    ] {
        let (found, text) = demo(arguments);
        assert_eq!(found, Some(code), "{arguments:?} {text}");
        assert!(text.contains(expected), "{arguments:?} {text}");
    }
}

/// Transforme sur place. L'espace de travail séparé et le retour sont testés dans imbolo-evolve.
fn become_hexagonal(root: &Path) {
    let path = root.join("fw.toml");
    let manifest = Manifest::parse(&fs::read_to_string(&path).unwrap()).unwrap();
    let plan = Plan::compute(root, &manifest, &Request::Hexagonal).unwrap();
    fs::write(path, plan.manifest.to_string()).unwrap();
    plan.sources.apply(root).unwrap();
    plan.changes.apply(root).unwrap();
}

/// Les projets partagent leur dossier de compilation : un seul scénario à la fois.
fn alone() -> MutexGuard<'static, ()> {
    static ALONE: Mutex<()> = Mutex::new(());
    ALONE.lock().unwrap_or_else(PoisonError::into_inner)
}

#[test]
fn le_crud_fonctionne_avec_sqlite() {
    let _alone = alone();
    let hexagonal = scenario("hexagonal", "sqlite", &["aucun"], None);
    let n_tiers = scenario("n-tiers", "sqlite", &["serveur"], None);
    let vue = ["serveur", "--gabarits", "vue", "--theme", "bootstrap"];
    let vue = scenario("n-tiers", "sqlite", &vue, None);
    assert!(
        hexagonal == n_tiers && n_tiers == vue,
        "l'API dépend de l'organisation ou des pages"
    );
}

#[test]
fn le_crud_fonctionne_avec_postgres() {
    works_with("postgres", "FW_TEST_POSTGRES_URL");
}

#[test]
fn le_crud_fonctionne_avec_mysql() {
    works_with("mysql", "FW_TEST_MYSQL_URL");
}

/// Sans l'adresse d'un serveur, la base est ignorée, sauf dans la CI.
fn works_with(database: &str, variable: &str) {
    let _alone = alone();
    match std::env::var(variable) {
        Ok(url) => drop(scenario("n-tiers", database, &["aucun"], Some(url))),
        Err(_) => assert!(
            std::env::var_os("FW_TEST_ALL_DATABASES").is_none(),
            "{variable}"
        ),
    }
}

/// Projet réduit à son API.
const BARE: [&str; 5] = ["new", "essai", "--no-git", "--interface", "aucun"];

#[test]
fn un_refus_ne_laisse_aucune_trace() {
    let parent = tempfile::tempdir().unwrap();
    succeeds(&fw(parent.path(), &BARE));
    let root = parent.path().join("essai");
    let refused = |arguments: &[&str]| {
        let before = snapshot(&root);
        let output = fw(
            &root,
            &[&["generate", "resource", "--public"], arguments].concat(),
        );
        assert_eq!(output.status.code(), Some(2), "{arguments:?} {output:?}");
        assert_eq!(snapshot(&root), before, "{arguments:?}");
    };
    for arguments in [
        &["produit", "nom:text"][..],
        &["Produit"],
        &["Produit", "nom"],
        &["Produit", "nom:nombre"],
        &["Produit", "nom:text,max=300", "etat:choice"],
        &["Produit", "nom:text", "--hint", "absent=Aide"],
        &["Produit", "id:int"],
        &["Produit", "type:text"],
        &["Produit", "a:int", "a:text"],
        &["Produit", "a:int", "--module", "../x"],
        &["Produit", "a:Inconnu"],
        &["Produit", "a:Produit"],
        &["Produit", "a:Categorie_x"],
        &["Produit", "nom:text", "a:Inconnu,many"],
    ] {
        refused(arguments);
    }

    // Sans comptes, des URL protégées ne serviraient à personne.
    let before = snapshot(&root);
    let output = fw(&root, &["generate", "resource", "Produit", "nom:text"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("fw add auth"));
    assert_eq!(snapshot(&root), before);

    // Conflit découvert après plusieurs écritures : tout est défait.
    let test = root.join("app/tests/produits_produits.rs");
    fs::write(&test, "// à moi\n").unwrap();
    refused(&["Produit", "nom:text"]);
    fs::remove_file(&test).unwrap();

    succeeds(&fw(
        &root,
        &["generate", "resource", "Produit", "nom:text", "--public"],
    ));
    // Un lien reste dans un module, et n'ajoute pas un nom déjà pris.
    refused(&["Avis", "produit:Produit", "--module", "retours"]);
    refused(&["Avis", "note:int", "photo:file"]);
    refused(&["Avis", "note:int", "photo:text", "photo:file?"]);
    refused(&["Avis", "photo:file?"]);
    let same = ["--module", "produits"];
    refused(&[&["Avis", "produit:Produit", "produit:text"], &same[..]].concat());
    for module in ["absent", "../x", "produits"] {
        fs::write(root.join("modules/produits/src/demo.rs"), "// à moi\n").unwrap();
        let before = snapshot(&root);
        let output = fw(&root, &["generate", "demo", module]);
        assert_eq!(output.status.code(), Some(2), "{module} {output:?}");
        assert_eq!(snapshot(&root), before, "{module}");
    }
    fs::remove_file(root.join("modules/produits/src/demo.rs")).unwrap();
    let domain = root.join("modules/produits/src/domain/produit.rs");
    fs::write(&domain, "// règles écrites à la main\n").unwrap();
    refused(&["Produit", "nom:text"]);
}
