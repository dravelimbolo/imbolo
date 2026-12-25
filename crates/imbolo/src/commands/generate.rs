//! Commande `fw generate`.

use std::path::Path;
use std::process::ExitCode;

use anyhow::bail;
use clap::{Args, Subcommand};
use imbolo_codegen::Changes;
use imbolo_manifest::Database;
use imbolo_scaffold::resource::{self, Label, Part, Resource};

use crate::client;
use crate::project::Project;

#[derive(Debug, Subcommand)]
pub enum Target {
    /// Met à jour le câblage des modules selon fw.toml
    Wiring,
    /// Met à jour les types du client selon les URL de l'application, et sa mise en forme
    Client,
    /// Crée une ressource complète : modèle, service, stockage, URL, migration et tests
    Resource(Arguments),
    /// Écrit les exemples d'un module, à adapter puis à ajouter avec fw demo
    Demo {
        /// Module concerné
        #[arg(value_name = "MODULE")]
        module: String,
    },
}

#[derive(Debug, Args)]
pub struct Arguments {
    /// Nom au singulier, par exemple Produit
    name: String,
    /// Champs nom:type,attribut comme note:int,min=1,max=5
    ///
    /// Types : text, longtext, email, url, phone, color, slug, choice=a/b, int, bool, date, datetime, file? pour un fichier joint, ou une ressource du module, comme categorie:Categorie.
    ///
    /// Ajouter ? après le type si la valeur est facultative, puis les attributs, séparés par des virgules : unique, index, min=1, max=80, default=valeur. Après une ressource : unique pour un à un, many pour plusieurs à plusieurs.
    #[arg(required = true, value_name = "CHAMP")]
    fields: Vec<Part>,
    /// Module qui reçoit la ressource, créé au besoin [défaut : nom au pluriel]
    #[arg(long, value_name = "NOM")]
    module: Option<String>,
    /// Pluriel employé dans les URL [défaut : nom suivi de s]
    #[arg(long, value_name = "NOM")]
    plural: Option<String>,
    /// Ouvre toutes les URL, même en écriture, sans connexion
    #[arg(long)]
    public: bool,
    /// Texte affiché pour un champ, la ressource ou son pluriel, comme echeance=Échéance. Peut se répéter
    #[arg(long = "label", value_name = "NOM=TEXTE")]
    labels: Vec<Label>,
    /// Aide affichée sous le libellé d'un champ, comme isbn="13 chiffres". Peut se répéter
    #[arg(long = "hint", value_name = "CHAMP=TEXTE")]
    hints: Vec<Label>,
}

pub fn run(project: &Project, target: &Target) -> anyhow::Result<ExitCode> {
    match target {
        Target::Wiring => wiring(project),
        Target::Client => update_client(project),
        Target::Resource(arguments) => resource(project, arguments),
        Target::Demo { module } => demo(project, module),
    }
}

fn wiring(project: &Project) -> anyhow::Result<ExitCode> {
    let files = imbolo_codegen::generate(&project.root, &project.manifest)?;
    let changes = Changes::compute(&project.root, files)?;
    if changes.actions().is_empty() {
        println!("Câblage : déjà à jour");
    }
    for (path, action) in changes.actions() {
        println!("{action:<10} {}", path.display());
    }
    changes.apply(&project.root)?;
    Ok(ExitCode::SUCCESS)
}

fn update_client(project: &Project) -> anyhow::Result<ExitCode> {
    if project.manifest.client().is_none() {
        bail!("ce projet n'a pas de client : fw add react");
    }
    println!("Compilation...");
    if client::update(project)? {
        println!("client/openapi.json mis à jour");
    } else {
        println!("client/openapi.json : déjà à jour");
    }
    if client::is_installed(&project.root) {
        client::npm(&project.root, &["run", "--silent", "api"])?;
        // Les écrans créés avant l'installation des outils n'ont pas encore été mis en forme.
        client::npm(&project.root, &["run", "--silent", "format"])?;
        println!("Types produits dans client/src/api/generated");
    } else {
        println!("Installer les outils du client : {}", client::INSTALL);
    }
    Ok(ExitCode::SUCCESS)
}

fn demo(project: &Project, module: &str) -> anyhow::Result<ExitCode> {
    for file in imbolo_scaffold::demo::add(&project.root, &project.manifest, module)? {
        println!("{}", file.display());
    }
    println!(
        "\nAdapter les valeurs dans modules/{module}/src/demo.rs\nLes ajouter à la base : fw migrate, puis fw demo"
    );
    Ok(ExitCode::SUCCESS)
}

fn resource(project: &Project, arguments: &Arguments) -> anyhow::Result<ExitCode> {
    let default = format!("{}s", resource::snake(&arguments.name));
    let plural = arguments.plural.clone().unwrap_or(default);
    let (mut fields, mut files) = (Vec::new(), Vec::new());
    for part in arguments.fields.iter().cloned() {
        match part {
            Part::Field(field) => fields.push(field),
            Part::File(file) => files.push(file),
        }
    }
    let mut resource = Resource {
        name: arguments.name.clone(),
        module: arguments.module.clone().unwrap_or_else(|| plural.clone()),
        plural,
        database: project
            .manifest
            .defaults()
            .database
            .unwrap_or(Database::Sqlite),
        is_public: arguments.public,
        fields,
        files,
        labels: resource::Labels::default(),
    };
    resource.set_labels(&arguments.labels)?;
    resource.set_hints(&arguments.hints)?;
    let date = jiff::Timestamp::now()
        .strftime("m%Y%m%d_%H%M%S")
        .to_string();
    let files = resource::add(&project.root, &project.manifest, &resource, &date)?;
    client::format(&project.root, &files);
    for file in &files {
        println!("{}", file.display());
    }
    println!(
        "\nRessource disponible sur /api/v1/{}/{}",
        resource.module, resource.plural
    );
    if resource.is_public {
        println!("Attention : chacun peut lire et modifier ces données sans se connecter");
    } else {
        println!("Lecture : personnes connectées. Écriture : rôle admin");
        if is_registration_open(&project.root) {
            println!(
                "Attention : tant que l'inscription est ouverte dans modules/auth/src/lib.rs, chacun peut s'inscrire puis lire ces données"
            );
        }
    }
    println!("Préparer la base : fw migrate\nLancer les tests : cargo test --workspace");
    if project.manifest.client().is_some() {
        println!("Mettre à jour les types du client : fw generate client");
    }
    Ok(ExitCode::SUCCESS)
}

/// Indique si le module des comptes laisse chacun s'inscrire.
fn is_registration_open(root: &Path) -> bool {
    let text = std::fs::read_to_string(root.join("modules/auth/src/lib.rs"));
    text.is_ok_and(|text| text.contains("open_registration: true"))
}
