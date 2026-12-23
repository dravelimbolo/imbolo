//! Contrôle des textes de pages sans traduction.

#![allow(clippy::unwrap_used)]

use std::fs;

use fw_manifest::Manifest;

const MANIFEST: &str = "[architecture]\ncode = \"n-tiers\"\ndeploiement = \"monolithe\"\n[interface]\nclients = [\"serveur\"]\n[modules.stock]\ndatabase = \"sqlite\"\nresources = [\"article\"]\n";

const FILES: [(&str, &str); 7] = [
    ("traductions/en.toml", "\"Commun\" = \"Shared\"\n"),
    ("modules/stock/traductions/en.toml", "\"Nom\" = \"Name\"\n"),
    (
        "interface/templates/accueil.html",
        "{{ frame.t(\"Commun\") }}\n{{ frame.t(\"Nom\") }}\n",
    ),
    // Le menu généré n'est pas à corriger ici.
    (
        "interface/templates/generated/navigation.html",
        "{{ frame.t(\"Articles\") }}",
    ),
    // « Annuler » est fourni par Imbolo.
    (
        "modules/stock/templates/article/liste.html",
        "{{ frame.t(\"Annuler\") }}{{ frame.t(\"Nom\") }}{{ frame.t(\"Commun\") }}\n{{ frame.t(\"Prix\") }}{{ frame.t(\"Prix\") }}",
    ),
    (
        "modules/stock/src/controllers/article.rs",
        "pub const PATH: &str = \"/articles\";\n",
    ),
    (
        "modules/stock/src/controllers/article_pages.rs",
        "pub const PATH: &str = \"/pages/articles\";\npub const TITLE: &str = \"Articles\";\n",
    ),
];

#[test]
fn donne_le_fichier_et_la_ligne_de_chaque_texte() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path();
    for (path, text) in FILES {
        let path = root.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    let find = |languages: &str| {
        let manifest = Manifest::parse(&format!("{languages}\n{MANIFEST}")).unwrap();
        let missing = fw_codegen::untranslated(root, &manifest).unwrap();
        missing.iter().map(ToString::to_string).collect::<Vec<_>>()
    };
    let module = "modules/stock/traductions/en.toml";
    assert_eq!(
        find("langues = [\"fr\", \"en\"]"),
        [
            // Le texte d'un module n'est pas disponible dans les pages communes.
            "interface/templates/accueil.html:2 : « Nom » n'est pas traduit dans traductions/en.toml".to_owned(),
            format!("modules/stock/templates/article/liste.html:2 : « Prix » n'est pas traduit dans {module}"),
            format!("modules/stock/src/controllers/article_pages.rs:2 : « Articles » n'est pas traduit dans {module}"),
        ]
    );
    assert!(find("").is_empty());
    assert!(find("langues = [\"fr\"]").is_empty());
    fs::write(root.join(module), "[a]\n").unwrap();
    let manifest = format!("langues = [\"fr\", \"en\"]\n{MANIFEST}");
    let manifest = Manifest::parse(&manifest).unwrap();
    assert!(fw_codegen::untranslated(root, &manifest).is_err());
}
