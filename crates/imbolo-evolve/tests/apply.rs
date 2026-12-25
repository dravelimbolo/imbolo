//! Extraction réelle sur des copies de l'application témoin.

#![allow(clippy::unwrap_used)]

mod common;

use std::fs;
use std::io::{Read, Write};
use std::net::TcpStream;

use common::{Build, DISPLAYED_CHOICES, Project, request};
use imbolo_evolve::{Applied, EvolveError, Mode, launch};

const DECIDED: &[&str] = &["passer_commande"];

fn apply(project: &Project, transactions: &[&str]) -> Result<Applied, EvolveError> {
    let _build = Build::reserve(project);
    let request = request("commandes", transactions);
    imbolo_evolve::apply(project.root(), &project.manifest(), &request, &mut |_| {})
}

/// Envoie une requête et rend son code et son corps.
fn http(base_url: &str, method: &str, path: &str, body: &str) -> (u16, String) {
    let address = base_url.trim_start_matches("http://");
    let mut stream = TcpStream::connect(address).unwrap();
    let length = body.len();
    write!(stream, "{method} {path} HTTP/1.1\r\nHost: {address}\r\nContent-Type: application/json\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n{body}").unwrap();
    let mut response = String::new();
    stream.read_to_string(&mut response).unwrap();
    let status = response.split(' ').nth(1).unwrap().parse().unwrap();
    (
        status,
        response.split_once("\r\n\r\n").unwrap().1.to_owned(),
    )
}

#[test]
fn extrait_commandes_sans_toucher_au_metier() {
    let project = Project::with_git();
    let before = project.snapshot();
    let applied = apply(&project, DECIDED).unwrap();
    assert_eq!(applied.branch, "evolution/commandes-microservices");
    assert_eq!(
        project.snapshot(),
        before,
        "le dossier du développeur ne change pas"
    );
    let changed = project.git(&["diff", "--name-only", "main", &applied.branch]);
    let technical = |path: &str| {
        path.starts_with("generated/")
            || path.starts_with("deploiement/")
            || [
                "fw.toml",
                "Cargo.lock",
                ".fw/generated.toml",
                DISPLAYED_CHOICES,
            ]
            .contains(&path)
    };
    assert!(changed.lines().all(technical), "{changed}");
    assert!(matches!(
        apply(&project, DECIDED),
        Err(EvolveError::BranchExists(_))
    ));

    // Une panne du service n'arrête pas le reste de l'application.
    project.git(&["merge", "--quiet", "--ff-only", &applied.branch]);
    let build = Build::reserve(&project);
    build.verify(&project);
    let mut running = launch(
        project.root(),
        &project.manifest(),
        &build.target(),
        &Mode::Test,
    )
    .unwrap();
    let url = running.base_url.clone();
    let product = r#"{"name":"Lampe","price_cents":1500,"stock":5}"#;
    let (status, created) = http(&url, "POST", "/api/v1/catalogue/produits", product);
    assert_eq!(status, 201);
    let (_, rest) = created.split_once("\"id\":").unwrap();
    let id = rest.split(',').next().unwrap();
    let order = |reference: &str| {
        format!(r#"{{"reference":"{reference}","product_id":{id},"quantity":2}}"#)
    };
    assert_eq!(http(&url, "POST", "/api/v1/commandes", &order("a")).0, 201);
    assert_eq!(
        http(&url, "POST", "/api/v1/catalogue/reserve", "[\"k\",1,1]").0,
        404
    );
    running.stop("commandes").unwrap();
    assert_eq!(http(&url, "POST", "/api/v1/commandes", &order("b")).0, 503);
    let (status, body) = http(&url, "GET", &format!("/api/v1/catalogue/produits/{id}"), "");
    assert_eq!(status, 200);
    assert!(body.contains("\"stock\":3"), "{body}");
}

#[test]
fn refuse_avant_de_commencer() {
    let project = Project::with_git();
    let undecided = apply(&project, &[]);
    assert!(matches!(undecided, Err(EvolveError::Undecided(names)) if names == DECIDED));
    fs::write(project.root().join("brouillon.txt"), "à moi").unwrap();
    assert!(matches!(
        apply(&project, DECIDED),
        Err(EvolveError::Dirty(_))
    ));
    assert_eq!(project.read("brouillon.txt"), "à moi");

    let nested = Project::with_git();
    let inner = nested.root().join("sous-projet");
    fs::create_dir(&inner).unwrap();
    let request = request("commandes", DECIDED);
    let result = imbolo_evolve::apply(&inner, &nested.manifest(), &request, &mut |_| {});
    assert!(matches!(result, Err(EvolveError::NotRepositoryRoot(_))));
}

#[test]
fn refuse_un_projet_dont_les_tests_echouent() {
    let project = Project::with_git();
    project.edit(
        "modules/commandes/src/domain/mod.rs",
        "Some(4_500)",
        "Some(1)",
    );
    project.commit("test en échec");
    let error = apply(&project, DECIDED).unwrap_err();
    assert!(matches!(error, EvolveError::FailedBefore(_)), "{error}");
    project.assert_untouched();
}

#[test]
fn revient_a_l_etat_initial_si_les_tests_echouent_ensuite() {
    let project = Project::with_git();
    let test = "#[test]\nfn reste_local() {\n    let manifest = include_str!(\"../../fw.toml\");\n    assert!(!manifest.contains(\"service\"));\n}\n";
    fs::write(project.root().join("app/tests/local.rs"), test).unwrap();
    project.commit("test lié à l'architecture");
    let error = apply(&project, DECIDED).unwrap_err();
    assert!(matches!(error, EvolveError::FailedAfter(_)), "{error}");
    assert!(error.to_string().contains("reste_local"), "{error}");
    project.assert_untouched();
}
