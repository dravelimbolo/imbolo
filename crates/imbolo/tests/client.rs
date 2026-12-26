//! Client séparé : ajout à un projet existant, puis contrôles avec Node.

#![allow(clippy::unwrap_used)]

mod common;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Output;
use std::sync::{Mutex, PoisonError};

use common::{command, fw, snapshot, succeeds};

const RESOURCE: [&str; 26] = [
    "generate",
    "resource",
    "Produit",
    "nom:text",
    "prix:int",
    "actif:bool",
    "note:text?",
    "remise:int?",
    "neuf:bool?",
    "sortie:date",
    "promotion:datetime?",
    "photo:file?",
    "--module",
    "catalogue",
    "--label",
    "Produit=Pièce détachée",
    "--label",
    "produits=Pièces détachées",
    "--label",
    "nom=Désignation",
    "--label",
    "sortie=Date de sortie",
    "--label",
    "promotion=Fin de l'offre",
    "--label",
    "photo=Aperçu",
];

/// Des liens vers la même ressource, dont le premier champ.
const LINKED_RESOURCE: [&str; 9] = [
    "generate",
    "resource",
    "Article",
    "produit:Produit",
    "titre:text",
    "remplace:Produit?",
    "complements:Produit,many",
    "--module",
    "catalogue",
];

/// Deux colonnes au plus : la liste devient des tuiles.
const SHORT_RESOURCE: [&str; 8] = [
    "generate",
    "resource",
    "Rayon",
    "nom:text",
    "rang:int?",
    "recit:longtext?",
    "--module",
    "catalogue",
];

/// Un nom seul : la fiche n'a aucune autre valeur.
const NAMED_RESOURCE: [&str; 6] = [
    "generate",
    "resource",
    "Etiquette",
    "nom:text",
    "--module",
    "catalogue",
];

const PUBLIC_RESOURCE: [&str; 10] = [
    "generate",
    "resource",
    "Avis",
    "publie:bool?",
    "vu:datetime",
    "capture:file?",
    "piece_jointe:file?",
    "--public",
    "--plural",
    "avis",
];

/// Chaque saisie, avec ses attributs et sa valeur de départ.
const FULL_RESOURCE: [&str; 25] = [
    "generate",
    "resource",
    "Fiche",
    "nom:text,min=2,max=80",
    "courriel:email,unique",
    "adresse:slug",
    "telephone:phone?",
    "site:url?",
    "teinte:color,default=#0f5c4a",
    "texte:longtext?",
    "note:int,min=1,max=5,default=3",
    "age:int?,min=18",
    "statut:choice=actif/en_attente,default=en_attente",
    "niveau:choice=debutant/expert?",
    "accepte:bool,default=true",
    "tarif:decimal,min=0,default=9.90",
    "poids:decimal?,scale=3",
    "ouverture:time,default=08:30",
    "depart:time?",
    "--public",
    "--module",
    "annuaire",
    "--hint",
    "nom=Prénom et nom",
    "--label=niveau=Niveau d'étude",
];

/// Nom déjà pris par un composant, libellés qui commencent pareil et beaucoup de champs.
const WIDE_RESOURCE: [&str; 17] = [
    "generate",
    "resource",
    "Ligne",
    "nom:text",
    "nom_complet:text?",
    "prix:int",
    "prix_achat:int?",
    "actif:bool",
    "actif_web:bool?",
    "note:text?",
    "remise:int?",
    "poids:int?",
    "marque:text?",
    "couleur:text?",
    "neuf:bool?",
    "--module",
    "stock",
];

fn create(parent: &Path, interface: &str) -> PathBuf {
    let arguments = [
        "new",
        "essai",
        "--no-git",
        "--no-auth",
        "--interface",
        interface,
    ];
    succeeds(&fw(parent, &arguments));
    parent.join("essai")
}

/// Contenu des dossiers donnés, avec des chemins relatifs au projet.
fn contents(root: &Path, directories: &[&str]) -> BTreeMap<PathBuf, Vec<u8>> {
    let files = directories
        .iter()
        .flat_map(|directory| snapshot(&root.join(directory)));
    files
        .map(|(path, content)| (path.strip_prefix(root).unwrap().to_owned(), content))
        .collect()
}

#[test]
fn ajoute_un_client_sans_toucher_aux_pages_du_serveur() {
    let parent = tempfile::tempdir().unwrap();
    let root = &create(parent.path(), "serveur");
    succeeds(&fw(root, &["add", "auth"]));
    succeeds(&fw(root, &RESOURCE));
    succeeds(&fw(root, &FULL_RESOURCE));
    let written = ["app", "interface", "modules"];
    let before = contents(root, &written);
    succeeds(&fw(root, &["add", "react"]));
    assert_eq!(contents(root, &written), before);

    let before = snapshot(root);
    assert!(!fw(root, &["add", "react"]).status.success());
    assert_eq!(snapshot(root), before);

    // Une ressource créée après le client donne exactement les mêmes écrans.
    let parent = tempfile::tempdir().unwrap();
    let other = &create(parent.path(), "react");
    succeeds(&fw(other, &["add", "auth"]));
    succeeds(&fw(other, &RESOURCE));
    succeeds(&fw(other, &FULL_RESOURCE));
    let screens = ["client/src"];
    assert_eq!(contents(root, &screens), contents(other, &screens));
    let module = fs::read_to_string(other.join("modules/auth/src/lib.rs")).unwrap();
    assert!(module.contains("\"/app/auth/mot-de-passe\""));
}

/// Les pages d'un compte sans interface passent au client, message compris.
#[test]
fn donne_un_client_a_une_api_existante() {
    for kind in ["react", "vue", "angular"] {
        gives_client(kind);
    }
}

fn gives_client(kind: &str) {
    let parent = tempfile::tempdir().unwrap();
    let root = &create(parent.path(), "aucun");
    for module in ["auth", "mail"] {
        succeeds(&fw(root, &["add", module]));
    }
    succeeds(&fw(root, &WIDE_RESOURCE));
    succeeds(&fw(root, &["add", kind]));
    let module = fs::read_to_string(root.join("modules/auth/src/lib.rs")).unwrap();
    assert!(module.contains("\"/app/auth/mot-de-passe\""));
    let settings = root.join("client/src/generated/settings.ts");
    let settings = fs::read_to_string(settings).unwrap();
    assert!(settings.contains("sendsMessages: boolean = true"));
    for (path, content) in contents(root, &["client", "interface"]) {
        // Aucun emplacement de modèle ne reste à remplir.
        let text = String::from_utf8_lossy(&content);
        let is_marker = |text: &str| {
            let name = text.split("}}").next().unwrap_or_default();
            !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        };
        let marker = text.split("{{").skip(1).find(|text| is_marker(text));
        assert_eq!(marker, None, "{}", path.display());
    }
}

/// Demande Node et le réseau : lancé à part dans la CI.
#[test]
#[ignore = "demande Node, voir le travail Clients de la CI"]
fn le_client_react_passe_ses_controles() {
    verify("react");
}

#[test]
#[ignore = "demande Node, voir le travail Clients de la CI"]
fn le_client_vue_passe_ses_controles() {
    verify("vue");
}

#[test]
#[ignore = "demande Node, voir le travail Clients de la CI"]
fn le_client_angular_passe_ses_controles() {
    verify("angular");
}

/// Les projets partagent leur dossier de compilation : sans cette attente, un test lancerait
/// l'application qu'un autre vient de compiler.
fn launch(root: &Path, arguments: &[&str]) -> Output {
    static ALONE: Mutex<()> = Mutex::new(());
    let _alone = ALONE.lock().unwrap_or_else(PoisonError::into_inner);
    fw(root, arguments)
}

/// Le client et ses tests restent les mêmes après l'extraction d'un module.
fn verify(kind: &str) {
    let parent = tempfile::tempdir().unwrap();
    let root = &create(parent.path(), kind);
    let run = |program: &str, arguments: &[&str]| {
        succeeds(&command(program, root, arguments).output().unwrap());
    };
    succeeds(&fw(root, &["add", "auth"]));
    succeeds(&fw(root, &["add", "mail"]));
    succeeds(&fw(root, &RESOURCE));
    succeeds(&fw(root, &LINKED_RESOURCE));
    succeeds(&fw(root, &PUBLIC_RESOURCE));
    succeeds(&fw(root, &SHORT_RESOURCE));
    succeeds(&fw(root, &NAMED_RESOURCE));
    succeeds(&fw(root, &WIDE_RESOURCE));
    succeeds(&fw(root, &FULL_RESOURCE));
    run("npm", &["ci", "--prefix", "client", "--no-fund"]);
    // Un composant que Prettier modifierait passerait ensuite pour personnalisé.
    let ui = [
        "exec",
        "--prefix",
        "client",
        "--",
        "prettier",
        "--check",
        "client/src/ui",
    ];
    run("npm", &ui);
    succeeds(&launch(root, &["generate", "client"]));
    succeeds(&launch(root, &["check", "--only", "client"]));
    // Prettier vient de passer : les fichiers du thème sont pourtant toujours reconnus.
    succeeds(&fw(root, &["theme", "bootstrap"]));
    run("npm", &["run", "build", "--prefix", "client"]);
    succeeds(&launch(root, &["check", "--only", "client"]));
    succeeds(&fw(root, &["theme", "material"]));
    run("npm", &["install", "--prefix", "client", "--no-fund"]);
    run("npm", &ui);
    run("npm", &["run", "build", "--prefix", "client"]);
    run("npm", &["audit", "--prefix", "client"]);
    succeeds(&launch(root, &["check", "--only", "client"]));
    succeeds(&fw(root, &["theme", "tailwind"]));
    run("npm", &["install", "--prefix", "client", "--no-fund"]);
    run("npm", &ui);
    run("npm", &["run", "build", "--prefix", "client"]);
    run("npm", &["audit", "--prefix", "client"]);

    let manifest = root.join("fw.toml");
    let text = fs::read_to_string(&manifest).unwrap();
    let text = text.replace("\"monolithe-modulaire\"", "\"microservices\"");
    // Les tests gardent leurs textes français, même dans un navigateur en anglais.
    let text = text.replacen("schema = 1", "schema = 1\nlangues = [\"fr\", \"en\"]", 1);
    assert!(text.contains("langues"));
    let entry = "[modules.catalogue]\n";
    assert!(text.contains(entry) && text.contains("\"microservices\""));
    let extracted = text.replace(entry, &format!("{entry}execution = \"service\"\n"));
    fs::write(&manifest, extracted).unwrap();
    succeeds(&fw(root, &["generate", "wiring"]));
    succeeds(&launch(root, &["check", "--only", "client"]));

    // Une API modifiée sans mettre à jour le client est signalée.
    let path = root.join("client/openapi.json");
    let known = fs::read_to_string(&path).unwrap();
    fs::write(&path, known.replacen("\"prix\"", "\"tarif\"", 1)).unwrap();
    let refused = launch(root, &["check", "--only", "client"]);
    assert!(!refused.status.success());
    let output = [refused.stdout, refused.stderr].concat();
    let message = String::from_utf8_lossy(&output);
    assert!(message.contains("fw generate client"), "{message}");
}
