//! Comportement public du manifeste.

use imbolo_manifest::{
    CodeStyle, Database, Deployment, Execution, InterfaceKind, Manifest, ManifestError,
    TemplateSyntax, Theme, TransactionStrategy,
};

const VALID: &str = r#"# Projet de démonstration
[architecture]
code = "hexagonal"
deploiement = "monolithe-modulaire" # un seul processus

[modules.catalogue]
database = "postgres"

[modules.commandes]
database = "postgres"
depend_de = ["catalogue"]
"#;

fn with_modules(modules: &str) -> String {
    format!("[architecture]\ncode = \"hexagonal\"\ndeploiement = \"monolithe\"\n{modules}")
}

fn error(text: &str) -> ManifestError {
    Manifest::parse(text).expect_err("le manifeste doit être refusé")
}

#[test]
fn lit_l_exemple_du_document_de_vision() {
    let manifest = Manifest::parse(VALID).unwrap();
    assert_eq!(manifest.architecture().code, CodeStyle::Hexagonal);
    assert_eq!(
        manifest.architecture().deployment,
        Deployment::ModularMonolith
    );
    let orders = &manifest.modules()["commandes"];
    assert_eq!(orders.database, Some(Database::Postgres));
    assert_eq!(orders.depends_on, ["catalogue"]);
    assert_eq!(orders.execution, Execution::Local);
}

#[test]
fn conserve_le_texte_a_l_identique() {
    assert_eq!(Manifest::parse(VALID).unwrap().to_string(), VALID);
}

#[test]
fn modifie_seulement_l_execution() {
    let mut manifest = Manifest::parse(VALID).unwrap();
    manifest
        .set_execution("commandes", Execution::Service)
        .unwrap();
    assert_eq!(
        manifest.to_string(),
        format!("{VALID}execution = \"service\"\n")
    );
    let reread = Manifest::parse(&manifest.to_string()).unwrap();
    assert_eq!(reread.modules()["commandes"].execution, Execution::Service);
}

#[test]
fn refuse_de_modifier_un_module_absent() {
    let mut manifest = Manifest::parse(VALID).unwrap();
    let result = manifest.set_execution("absent", Execution::Service);
    assert!(matches!(result, Err(ManifestError::UnknownModule(name)) if name == "absent"));
    assert_eq!(manifest.to_string(), VALID);
}

#[test]
fn indique_la_ligne_d_une_valeur_inconnue() {
    let message = error(&VALID.replace("hexagonal", "spirale")).to_string();
    assert!(message.contains("line 3"), "{message}");
    assert!(message.contains("spirale"), "{message}");
}

#[test]
fn refuse_un_champ_inconnu() {
    let message = error(&VALID.replace("depend_de", "depends")).to_string();
    assert!(message.contains("depends"), "{message}");
}

#[test]
fn refuse_une_dependance_inconnue() {
    let message = error(&with_modules("[modules.a]\ndepend_de = [\"b\"]\n")).to_string();
    assert_eq!(
        message,
        "modules.a.depend_de : le module « b » n'existe pas"
    );
}

#[test]
fn refuse_les_cycles_en_montrant_le_chemin() {
    let modules = "[modules.a]\ndepend_de = [\"b\"]\n[modules.b]\ndepend_de = [\"c\"]\n[modules.c]\ndepend_de = [\"b\"]\n";
    assert!(
        matches!(error(&with_modules(modules)), ManifestError::Cycle(path) if path == ["b", "c", "b"])
    );
    let own = with_modules("[modules.a]\ndepend_de = [\"a\"]\n");
    assert!(matches!(error(&own), ManifestError::Cycle(path) if path == ["a", "a"]));
}

#[test]
fn accepte_une_dependance_partagee() {
    let modules = "[modules.a]\ndepend_de = [\"b\", \"c\"]\n[modules.b]\ndepend_de = [\"d\"]\n[modules.c]\ndepend_de = [\"d\"]\n[modules.d]\n";
    assert_eq!(
        Manifest::parse(&with_modules(modules))
            .unwrap()
            .modules()
            .len(),
        4
    );
}

#[test]
fn refuse_un_nom_ou_un_schema_invalide() {
    for name in ["Commandes", "\"../x\"", "1a", "\"\""] {
        let text = with_modules(&format!("[modules.{name}]\n"));
        assert!(
            matches!(error(&text), ManifestError::InvalidName(_)),
            "{name}"
        );
    }
    let text = format!("schema = 2\n{}", with_modules(""));
    assert!(matches!(error(&text), ManifestError::UnsupportedSchema(2)));
}

#[test]
fn enregistre_une_evolution_en_gardant_les_commentaires() {
    let mut manifest = Manifest::parse(VALID).unwrap();
    manifest.set_deployment(Deployment::Microservices);
    manifest
        .set_transaction("commandes", "passer", TransactionStrategy::Saga)
        .unwrap();
    let text = manifest.to_string();
    assert!(
        text.contains("deploiement = \"microservices\" # un seul processus"),
        "{text}"
    );
    let reread = Manifest::parse(&text).unwrap();
    assert_eq!(reread.architecture().deployment, Deployment::Microservices);
    assert_eq!(
        reread.modules()["commandes"].transactions["passer"],
        TransactionStrategy::Saga
    );
}

#[test]
fn encadre_les_abonnements() {
    let parse = |deployment: &str, base: &str, emitter: &str| {
        Manifest::parse(&format!(
            "[architecture]\ncode = \"hexagonal\"\ndeploiement = \"{deployment}\"\n[modules.a]\ndatabase = \"sqlite\"\ndepend_de = [\"b\"]\n[modules.b]\n{base}\necoute = [\"{emitter}\"]\n"
        ))
    };
    let database = "database = \"sqlite\"";
    // `a` appelle `b`, qui l'écoute : ce n'est pas un cycle.
    for deployment in ["evenementiel", "microservices"] {
        let manifest = parse(deployment, database, "a").unwrap();
        assert_eq!(manifest.modules()["b"].listens_to, ["a"]);
    }
    for (deployment, base, emitter, expected) in [
        ("monolithe-modulaire", database, "a", "fw evolve"),
        ("evenementiel", "", "a", "base"),
        ("evenementiel", "database = \"mongodb\"", "a", "base SQL"),
        ("evenementiel", database, "b", "lui-même"),
        ("evenementiel", database, "z", "n'existe pas"),
    ] {
        let error = parse(deployment, base, emitter).unwrap_err().to_string();
        assert!(error.contains(expected), "{error}");
    }
}

#[test]
fn reserve_mongodb_aux_modules_qui_n_ont_pas_besoin_de_sql() {
    let module = |name: &str| with_modules(&format!("[modules.{name}]\ndatabase = \"mongodb\"\n"));
    let manifest = Manifest::parse(&module("annuaire")).unwrap();
    assert_eq!(
        manifest.modules()["annuaire"].database,
        Some(Database::Mongodb)
    );
    for name in ["auth", "notifications"] {
        assert!(matches!(
            error(&module(name)),
            ManifestError::DocumentsRefused(refused) if refused == name
        ));
    }
    let default = with_modules("[defaults]\ndatabase = \"mongodb\"\n");
    assert!(matches!(error(&default), ManifestError::DocumentsByDefault));

    // Un module repris d'un autre projet garde MongoDB, même si ce projet propose SQLite.
    let mut target = Manifest::parse(&with_modules("[defaults]\ndatabase = \"sqlite\"\n")).unwrap();
    target
        .import_module("annuaire", &manifest.modules()["annuaire"])
        .unwrap();
    assert_eq!(
        target.modules()["annuaire"].database,
        Some(Database::Mongodb)
    );
}

#[test]
fn un_service_ne_prend_pas_la_place_d_un_autre_processus() {
    let text = with_modules("[modules.application]\n[modules.stock]\n");
    let mut manifest = Manifest::parse(&text).unwrap();
    assert!(matches!(
        manifest.set_execution("application", Execution::Service),
        Err(ManifestError::ReservedService(_))
    ));
    assert!(manifest.set_execution("stock", Execution::Service).is_ok());
    let written = text.replace("application]\n", "application]\nexecution = \"service\"\n");
    assert!(matches!(error(&written), ManifestError::ReservedService(_)));
}

#[test]
fn ajoute_une_interface_sans_toucher_au_reste() {
    let text = "# à garder\n[architecture]\ncode = \"hexagonal\"\ndeploiement = \"monolithe\"\n";
    let mut manifest = Manifest::parse(text).unwrap();
    assert!(manifest.interface().is_none());
    manifest
        .add_interface(InterfaceKind::Server, Theme::Neutral)
        .unwrap();
    let added = "\n[interface]\nclients = [\"serveur\"]\ntheme = \"neutre\"\n";
    assert_eq!(manifest.to_string(), format!("{text}{added}"));
    assert!(manifest.has_interface(InterfaceKind::Server));
    let again = manifest.add_interface(InterfaceKind::Server, Theme::Neutral);
    assert!(matches!(again, Err(ManifestError::DuplicateInterface(_))));
}

#[test]
fn garde_un_seul_client_a_cote_du_serveur() {
    let text = "[architecture]\ncode = \"hexagonal\"\ndeploiement = \"monolithe\"\n[interface]\nclients = [\"serveur\"]\n";
    let mut manifest = Manifest::parse(text).unwrap();
    assert_eq!(manifest.client(), None);
    manifest
        .add_interface(InterfaceKind::React, Theme::Neutral)
        .unwrap();
    assert_eq!(manifest.client(), Some(InterfaceKind::React));
    assert!(manifest.to_string().contains("\"serveur\", \"react\""));
}

#[test]
fn refuse_une_interface_vide_repetee_ou_inconnue() {
    for clients in ["", "\"serveur\", \"serveur\"", "\"inconnu\""] {
        let text = format!(
            "[architecture]\ncode = \"hexagonal\"\ndeploiement = \"monolithe\"\n[interface]\nclients = [{clients}]\n"
        );
        assert!(Manifest::parse(&text).is_err(), "{clients}");
    }
}

#[test]
fn choisit_la_syntaxe_des_pages_du_serveur() {
    let mut manifest = Manifest::parse(&with_modules("")).unwrap();
    let refused = manifest.set_template_syntax(TemplateSyntax::Vue);
    assert!(matches!(refused, Err(ManifestError::SyntaxWithoutPages)));

    let mut client = manifest.clone();
    client
        .add_interface(InterfaceKind::Vue, Theme::Neutral)
        .unwrap();
    let refused = client.set_template_syntax(TemplateSyntax::Vue);
    assert!(matches!(refused, Err(ManifestError::SyntaxWithoutPages)));

    manifest
        .add_interface(InterfaceKind::Server, Theme::Neutral)
        .unwrap();
    assert_eq!(manifest.template_syntax(), TemplateSyntax::Askama);
    manifest.set_template_syntax(TemplateSyntax::Vue).unwrap();
    manifest.set_theme(Theme::Bootstrap).unwrap();
    manifest
        .add_interface(InterfaceKind::React, Theme::Neutral)
        .unwrap();
    assert_eq!(manifest.template_syntax(), TemplateSyntax::Vue);
}

#[test]
fn verifie_le_fuseau_des_pages() {
    let read = |clients: &str, zone: &str| {
        let interface = format!("[interface]\nclients = [\"{clients}\"]\nfuseau = \"{zone}\"\n");
        Manifest::parse(&format!("{}{interface}", with_modules("")))
    };
    let manifest = read("serveur", "Europe/Paris").unwrap();
    assert_eq!(manifest.zone(), Some("Europe/Paris"));
    for name in ["europe/paris", "Europe/Pari", "+02:00", ""] {
        let refused = read("serveur", name);
        assert!(
            matches!(refused, Err(ManifestError::UnknownZone(_))),
            "{name}"
        );
    }
    let refused = read("vue", "Europe/Paris");
    assert!(matches!(refused, Err(ManifestError::ZoneWithoutPages)));
}

#[test]
fn verifie_les_langues() {
    let read = |list: &str| Manifest::parse(&format!("langues = {list}\n{}", with_modules("")));
    let manifest = read(r#"["fr", "en", "pt-BR"]"#).unwrap();
    assert_eq!(manifest.languages(), ["fr", "en", "pt-BR"]);
    assert!(read("[]").unwrap().languages().is_empty());
    for list in [
        r#"["FR"]"#,
        r#"["fr", "fr"]"#,
        r#"["../fr"]"#,
        r#"["french"]"#,
        r#"[""]"#,
    ] {
        let refused = read(list);
        assert!(
            matches!(refused, Err(ManifestError::InvalidLanguage(_))),
            "{list}"
        );
    }
}

#[test]
fn refuse_un_module_qui_cacherait_une_adresse_de_l_application() {
    for name in ["api", "docs", "health"] {
        let text = with_modules(&format!("[modules.{name}]\n"));
        assert!(
            matches!(error(&text), ManifestError::ReservedAddress(_)),
            "{name}"
        );
    }
}
