//! Le déploiement suit la répartition des modules.

#![allow(clippy::unwrap_used)]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use fw_manifest::{Deployment, Execution, Manifest};

fn generate(manifest: &Manifest) -> BTreeMap<PathBuf, String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/boutique");
    fw_codegen::generate(&root, manifest).unwrap()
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
    assert!(before[dockerfile].contains("--locked -p boutique \\\n"));

    manifest.set_deployment(Deployment::Microservices);
    let service = Execution::Service;
    manifest.set_execution("commandes", service).unwrap();
    let after = generate(&manifest);
    let text = &after[compose];
    assert!(text.contains("\n  commandes:\n"), "{text}");
    assert!(text.contains("command: [\"commandes-service\"]"));
    assert!(text.contains("FW_COMMANDES_URL: http://commandes:3000"));
    assert!(text.contains("FW_CATALOGUE_INTERNAL_URL: http://application:3100"));
    assert!(after[dockerfile].contains("-p boutique -p commandes-service"));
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
