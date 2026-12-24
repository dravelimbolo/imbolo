//! Le déploiement suit la répartition des modules.

#![allow(clippy::unwrap_used)]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use imbolo_manifest::{Deployment, Execution, Manifest};

fn generate(manifest: &Manifest) -> BTreeMap<PathBuf, String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/boutique");
    imbolo_codegen::generate(&root, manifest).unwrap()
}

const MANIFEST: &str = r#"schema = 1

[architecture]
code = "hexagonal"
deploiement = "monolithe-modulaire"

[modules.catalogue]

[modules.commandes]
depend_de = ["catalogue"]
"#;

#[test]
fn un_module_extrait_devient_un_service_de_plus() {
    let compose = Path::new("deploiement/compose.yaml");
    let dockerfile = Path::new("deploiement/Dockerfile");
    let mut manifest = Manifest::parse(MANIFEST).unwrap();
    let before = generate(&manifest);
    assert!(!before[compose].contains("commandes"));
    // Un processus seul n'échange rien : ni certificat, ni réglage de plus.
    assert!(!before[compose].contains("tls") && !before[dockerfile].contains("tls"));
    assert!(before[dockerfile].contains("--locked -p boutique \\\n"));

    manifest.set_deployment(Deployment::Microservices);
    let service = Execution::Service;
    manifest.set_execution("commandes", service).unwrap();
    let after = generate(&manifest);
    let text = &after[compose];
    assert!(text.contains("\n  commandes:\n"), "{text}");
    assert!(text.contains("command: [\"commandes-service\"]"));
    assert!(text.contains("FW_COMMANDES_URL: https://commandes:3000"));
    assert!(text.contains("FW_CATALOGUE_INTERNAL_URL: https://application:3100"));
    assert!(after[dockerfile].contains("-p boutique -p commandes-service"));
}

/// Un processus compromis ne doit donner ni la clé d'un autre, ni celle de l'autorité.
#[test]
fn chaque_processus_recoit_seulement_son_certificat() {
    let mut manifest = Manifest::parse(MANIFEST).unwrap();
    manifest.set_deployment(Deployment::Microservices);
    let service = Execution::Service;
    manifest.set_execution("commandes", service).unwrap();
    let files = generate(&manifest);
    let text = &files[Path::new("deploiement/compose.yaml")];
    for name in ["application", "commandes"] {
        let start = text.find(&format!("\n  {name}:\n")).unwrap();
        let block = text[start..].split("\n\n").next().unwrap();
        assert!(
            block.contains(&format!("\"tls_{name}:/tls/{name}:ro\"")),
            "{block}"
        );
        assert_eq!(block.matches("tls_").count(), 1, "{block}");
    }
    assert_eq!(text.matches("tls_autorite:/tls/autorite").count(), 1);
    // `commandes` appelle `catalogue`, jamais l'inverse.
    let service = &files[Path::new("generated/commandes-service/src/main.rs")];
    assert!(service.contains("relay: Some(\"application\")") && service.contains("internal: None"));
    let wiring = &files[Path::new("generated/wiring/src/lib.rs")];
    assert!(wiring.contains("callers: &[\"commandes\"]"), "{wiring}");
}

#[test]
fn les_fichiers_ne_dependent_pas_de_la_machine() {
    let root = env!("CARGO_MANIFEST_DIR");
    let files = generate(&Manifest::parse(MANIFEST).unwrap());
    assert!(files.values().all(|text| !text.contains(root)));
    // Aucune valeur par défaut pour un secret : le démarrage est refusé sans elle.
    let compose = &files[Path::new("deploiement/compose.yaml")];
    assert!(compose.contains("${FW_INTERNAL_TOKEN:?"));
}
