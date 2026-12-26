//! Les droits restent valables quand un module devient un service.

#![allow(clippy::unwrap_used)]

mod common;

use std::path::{Path, PathBuf};

use common::{command, fw, succeeds};
use imbolo_evolve::{Mode, Running, launch};
use imbolo_manifest::Manifest;
use reqwest::{Certificate, Client, Identity, StatusCode, header};
use serde_json::json;

const PATH: &str = "/api/v1/catalogue/produits";
const PASSWORD: &str = "une phrase assez longue";

async fn login(client: &Client, url: &str, email: &str, password: &str) -> String {
    let request = client.post(format!("{url}/api/v1/auth/connexion"));
    let request = request.json(&json!({ "email": email, "password": password }));
    let response = request.send().await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let cookie = response.headers()[header::SET_COOKIE].to_str().unwrap();
    cookie.split(';').next().unwrap().to_owned()
}

/// L'inscription est fermée : l'administrateur crée le compte.
async fn register(client: &Client, url: &str, admin: &str, email: &str) -> String {
    let request = client.post(format!("{url}/api/v1/auth/comptes"));
    let request = request.header(header::COOKIE, admin);
    let request = request.json(&json!({ "email": email, "password": PASSWORD }));
    assert_eq!(request.send().await.unwrap().status(), StatusCode::CREATED);
    login(client, url, email, PASSWORD).await
}

/// Une personne nouvelle n'a aucun droit : l'administrateur lui en donne un.
async fn allow_reading(client: &Client, url: &str, admin: &str, reader: &str) {
    let identity = client.get(format!("{url}/api/v1/auth/moi"));
    let identity = identity.header(header::COOKIE, reader).send().await;
    let identity: serde_json::Value = identity.unwrap().json().await.unwrap();
    let rights = format!("{url}/api/v1/auth/comptes/{}/droits", identity["id"]);
    let request = client.put(rights).header(header::COOKIE, admin);
    let request = request.json(&json!({ "permissions": ["catalogue.produits.voir"] }));
    assert_eq!(request.send().await.unwrap().status(), StatusCode::OK);
}

async fn login_as_administrator(client: &Client, running: &Running) -> String {
    let administrator = running.administrator.as_ref().unwrap();
    let (email, password) = (&administrator.email, &administrator.password);
    login(client, &running.base_url, email, password).await
}

/// `fw evolve` relance tous les tests du projet, pages comprises, avant et après.
fn extract_catalogue(parent: &Path) -> PathBuf {
    let create = ["new", "essai"];
    succeeds(&fw(parent, &create));
    let root = &parent.join("essai");
    // Une ressource créée ensuite rejoint le tableau de bord sans autre geste.
    succeeds(&fw(root, &["add", "dashboard"]));
    let resource = [
        "generate",
        "resource",
        "Produit",
        "nom:text",
        "--module",
        "catalogue",
    ];
    succeeds(&fw(root, &resource));
    let git = |arguments: &[&str]| {
        succeeds(&command("git", root, arguments).output().unwrap());
    };
    // `fw evolve` crée aussi un commit : l'identité appartient au projet.
    git(&["config", "user.name", "Test"]);
    git(&["config", "user.email", "test@example.invalid"]);
    // Une évolution exige un Cargo.lock à jour et enregistré.
    succeeds(
        &command("cargo", root, &["generate-lockfile"])
            .output()
            .unwrap(),
    );
    git(&["add", "--all"]);
    git(&["commit", "--quiet", "--message", "départ"]);
    let evolve = [
        "evolve",
        "--module",
        "catalogue",
        "--to",
        "microservices",
        "--apply",
    ];
    succeeds(&fw(root, &evolve));
    git(&["switch", "--quiet", "evolution/catalogue-microservices"]);
    root.clone()
}

/// La documentation réunit l'application et le service.
fn describes_every_process(running: &Running) {
    let document = running.get("/openapi.json").unwrap();
    let document: serde_json::Value = serde_json::from_str(&document).unwrap();
    for path in [
        "/auth/connexion",
        "/catalogue/produits",
        "/catalogue/produits/{id}",
    ] {
        assert!(document["paths"].get(path).is_some(), "{path}");
    }
    let schemas = document["components"]["schemas"].as_object().unwrap();
    assert!(schemas.contains_key("ProduitRequest") && schemas.contains_key("Identity"));
    assert!(
        running
            .get("/documentation/")
            .unwrap()
            .contains("swagger-ui")
    );
}

async fn refuses_strangers(client: &Client, service: &str) {
    let answer = client.get(format!("{service}{PATH}")).send().await;
    assert!(answer.is_err(), "sans certificat");
}

/// Un service n'accepte que l'application : le test présente son certificat.
fn client_as_application(running: &Running) -> Client {
    let directory = running.application_certificate().unwrap();
    let read = |name: &str| std::fs::read(directory.join(name)).unwrap();
    let identity = [read("certificat.pem"), read("cle.pem")].concat();
    let authority = Certificate::from_pem(&read("autorite.pem")).unwrap();
    Client::builder()
        .identity(Identity::from_pem(&identity).unwrap())
        .tls_certs_only([authority])
        .build()
        .unwrap()
}

fn target() -> PathBuf {
    Path::new(env!("CARGO_TARGET_TMPDIR")).join("migrate")
}

/// Lance l'application et ses services avec des bases vides.
fn start(root: &Path) -> Running {
    let text = std::fs::read_to_string(root.join("fw.toml")).unwrap();
    let manifest = Manifest::parse(&text).unwrap();
    launch(root, &manifest, &target(), &Mode::Test).unwrap()
}

async fn dashboard(client: &Client, application: &str, cookie: &str) -> String {
    let request = client.get(format!("{application}/tableau-de-bord"));
    let request = request.header(header::COOKIE, cookie);
    let response = request.send().await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    response.text().await.unwrap()
}

async fn counts_what_each_person_can_read(client: &Client, application: &str, reader: &str) {
    let page = dashboard(client, application, reader).await;
    assert!(page.contains("<h2>Produits</h2>"), "{page}");
    // Une création par l'application, une par le service.
    assert!(
        page.contains(r#"<strong class="chiffre">2</strong>"#),
        "{page}"
    );
    let page = dashboard(client, application, "").await;
    assert!(!page.contains("Produits"), "{page}");
}

async fn administration(client: &Client, application: &str, cookie: &str) -> (u16, String) {
    let page = format!("{application}/administration/catalogue/produits");
    let request = client.get(page).header(header::COOKIE, cookie);
    let response = request.send().await.unwrap();
    (response.status().as_u16(), response.text().await.unwrap())
}

/// L'espace lit et écrit dans le service par les mêmes adresses que les autres clients.
async fn administers_a_service(client: &Client, application: &str, admin: &str) {
    let page = format!("{application}/administration/catalogue/produits/ajouter");
    let request = client.post(page).header(header::COOKIE, admin);
    let request = request.header("sec-fetch-site", "same-origin");
    let request = request.header(header::CONTENT_TYPE, "application/x-www-form-urlencoded");
    let request = request.body("nom=Lampe+du+service");
    let response = request.send().await.unwrap();
    assert_eq!(response.status(), StatusCode::OK, "la liste suit l'ajout");
    let (status, page) = administration(client, application, admin).await;
    assert_eq!(status, 200);
    assert!(page.contains("Lampe du service"), "{page}");
}

/// L'application et le service écrivent dans le même journal, une seule fois par action.
async fn notes_each_action_once(client: &Client, running: &Running, admin: &str) {
    let journal = "/api/v1/auth/journal?resource=catalogue.produits";
    let request = client.get(format!("{}{journal}", running.base_url));
    let response = request.header(header::COOKIE, admin).send().await.unwrap();
    let entries: serde_json::Value = response.json().await.unwrap();
    let email = &running.administrator.as_ref().unwrap().email;
    let entries: Vec<_> = entries.as_array().unwrap().iter().collect();
    for entry in &entries {
        assert_eq!(
            (&entry["action"], &entry["email"]),
            (&json!("ajout"), &json!(email))
        );
    }
    let titles: Vec<_> = entries.iter().map(|entry| &entry["title"]).collect();
    assert_eq!(titles, ["Lampe du service", "x", "x"]);
}

async fn dashboard_survives_a_stopped_service(client: &Client, mut running: Running) {
    let application = running.base_url.clone();
    let admin = login_as_administrator(client, &running).await;
    let reader = register(client, &application, &admin, "eve@exemple.fr").await;
    allow_reading(client, &application, &admin, &reader).await;
    running.stop("catalogue").unwrap();
    let page = dashboard(client, &application, &reader).await;
    assert!(page.contains("<h2>Produits</h2>"), "{page}");
    assert!(page.contains("Indisponible pour le moment"), "{page}");
    let (status, page) = administration(client, &application, &admin).await;
    assert_eq!(status, 503);
    assert!(page.contains("<h1>Produits</h1>"), "{page}");
}

#[tokio::test]
async fn chaque_processus_verifie_les_droits() {
    let parent = tempfile::tempdir().unwrap();
    let root = extract_catalogue(parent.path());

    imbolo_evolve::build(&root, &target()).unwrap();
    let mut running = start(&root);
    let application = running.base_url.clone();
    let service = running.service_url("catalogue").unwrap();
    assert_ne!(application, service);

    let client = Client::new();
    let direct = client_as_application(&running);
    refuses_strangers(&client, &service).await;
    let admin = login_as_administrator(&client, &running).await;
    let reader = register(&client, &application, &admin, "ada@exemple.fr").await;

    let read = async |url: &str, cookie: &str| {
        let client = if url == service { &direct } else { &client };
        let request = client
            .get(format!("{url}{PATH}"))
            .header(header::COOKIE, cookie);
        request.send().await.unwrap().status().as_u16()
    };
    let write = async |url: &str, cookie: &str, site: &str| {
        let client = if url == service { &direct } else { &client };
        let request = client
            .post(format!("{url}{PATH}"))
            .json(&json!({ "nom": "x" }));
        let request = request
            .header(header::COOKIE, cookie)
            .header("sec-fetch-site", site);
        request.send().await.unwrap().status().as_u16()
    };
    for url in [&application, &service] {
        assert_eq!(read(url, &reader).await, 403, "{url}");
    }
    allow_reading(&client, &application, &admin, &reader).await;
    for url in [&application, &service] {
        assert_eq!(read(url, "").await, 401, "{url}");
        assert_eq!(read(url, "session=faux").await, 401, "{url}");
        assert_eq!(read(url, &reader).await, 200, "{url}");
        assert_eq!(write(url, "", "none").await, 401, "{url}");
        assert_eq!(write(url, &reader, "same-origin").await, 403, "{url}");
        assert_eq!(write(url, &admin, "cross-site").await, 403, "{url}");
        assert_eq!(write(url, &admin, "same-origin").await, 201, "{url}");
    }

    describes_every_process(&running);
    counts_what_each_person_can_read(&client, &application, &reader).await;
    administers_a_service(&client, &application, &admin).await;
    notes_each_action_once(&client, &running, &admin).await;

    // Une déconnexion vaut aussitôt partout.
    let request = client.post(format!("{application}/api/v1/auth/deconnexion"));
    request
        .header(header::COOKIE, &reader)
        .send()
        .await
        .unwrap();
    assert_eq!(read(&service, &reader).await, 401);

    // Identité injoignable : le service refuse au lieu d'ouvrir l'accès.
    running.stop("application").unwrap();
    assert_eq!(read(&service, &admin).await, 503);
    drop(running);
    dashboard_survives_a_stopped_service(&client, start(&root)).await;
}
