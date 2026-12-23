//! Les droits restent valables quand un module devient un service.

#![allow(clippy::unwrap_used)]

mod common;

use std::path::{Path, PathBuf};

use common::{command, fw, succeeds};
use fw_evolve::{Mode, Running, launch};
use fw_manifest::Manifest;
use reqwest::{Certificate, Client, Identity, StatusCode, header};
use serde_json::json;

const PATH: &str = "/catalogue/produits";
const PASSWORD: &str = "une phrase assez longue";

async fn login(client: &Client, url: &str, email: &str, password: &str) -> String {
    let request = client.post(format!("{url}/auth/connexion"));
    let request = request.json(&json!({ "email": email, "password": password }));
    let response = request.send().await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let cookie = response.headers()[header::SET_COOKIE].to_str().unwrap();
    cookie.split(';').next().unwrap().to_owned()
}

async fn register(client: &Client, url: &str, email: &str) -> String {
    let request = client.post(format!("{url}/auth/inscription"));
    let request = request.json(&json!({ "email": email, "password": PASSWORD }));
    assert_eq!(request.send().await.unwrap().status(), StatusCode::CREATED);
    login(client, url, email, PASSWORD).await
}

/// `fw evolve` relance tous les tests du projet, pages comprises, avant et après.
fn extract_catalogue(parent: &Path) -> PathBuf {
    let create = ["new", "essai", "--interface", "serveur"];
    succeeds(&fw(parent, &create));
    let root = &parent.join("essai");
    succeeds(&fw(root, &["add", "auth"]));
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

#[tokio::test]
async fn chaque_processus_verifie_les_droits() {
    let parent = tempfile::tempdir().unwrap();
    let root = extract_catalogue(parent.path());

    let text = std::fs::read_to_string(root.join("fw.toml")).unwrap();
    let manifest = Manifest::parse(&text).unwrap();
    let target = Path::new(env!("CARGO_TARGET_TMPDIR")).join("migrate");
    fw_evolve::build(&root, &target).unwrap();
    let mut running = launch(&root, &manifest, &target, &Mode::Test).unwrap();
    let administrator = running.administrator.clone().unwrap();
    let application = running.base_url.clone();
    let service = running.service_url("catalogue").unwrap();
    assert_ne!(application, service);

    let client = Client::new();
    let direct = client_as_application(&running);
    refuses_strangers(&client, &service).await;
    let reader = register(&client, &application, "ada@exemple.fr").await;
    let admin = login(
        &client,
        &application,
        &administrator.email,
        &administrator.password,
    )
    .await;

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
        assert_eq!(read(url, "").await, 401, "{url}");
        assert_eq!(read(url, "session=faux").await, 401, "{url}");
        assert_eq!(read(url, &reader).await, 200, "{url}");
        assert_eq!(write(url, "", "none").await, 401, "{url}");
        assert_eq!(write(url, &reader, "same-origin").await, 403, "{url}");
        assert_eq!(write(url, &admin, "cross-site").await, 403, "{url}");
        assert_eq!(write(url, &admin, "same-origin").await, 201, "{url}");
    }

    describes_every_process(&running);

    // Une déconnexion vaut aussitôt partout.
    let request = client.post(format!("{application}/auth/deconnexion"));
    request
        .header(header::COOKIE, &reader)
        .send()
        .await
        .unwrap();
    assert_eq!(read(&service, &reader).await, 401);

    // Identité injoignable : le service refuse au lieu d'ouvrir l'accès.
    running.stop("application").unwrap();
    assert_eq!(read(&service, &admin).await, 503);
}
