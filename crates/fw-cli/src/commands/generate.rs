//! Commande `fw generate`.

use std::process::ExitCode;

use clap::{Args, Subcommand};
use fw_codegen::Changes;
use fw_manifest::Database;
use fw_scaffold::resource::{self, Field, Resource};

use crate::project::Project;

#[derive(Debug, Subcommand)]
pub enum Target {
    /// Met à jour le câblage des modules selon fw.toml
    Wiring,
    /// Crée une ressource complète : modèle, service, stockage, URL, migration et tests
    Resource(Arguments),
}

#[derive(Debug, Args)]
pub struct Arguments {
    /// Nom au singulier, par exemple Produit
    name: String,
    /// Champs nom:type avec text, int ou bool ; ajouter ? si la valeur est facultative
    #[arg(required = true, value_name = "CHAMP")]
    fields: Vec<Field>,
    /// Module qui reçoit la ressource, créé au besoin [défaut : nom au pluriel]
    #[arg(long, value_name = "NOM")]
    module: Option<String>,
    /// Pluriel employé dans les URL [défaut : nom suivi de s]
    #[arg(long, value_name = "NOM")]
    plural: Option<String>,
    /// Ouvre toutes les URL, même en écriture, sans connexion
    #[arg(long)]
    public: bool,
}

pub fn run(project: &Project, target: &Target) -> anyhow::Result<ExitCode> {
    match target {
        Target::Wiring => wiring(project),
        Target::Resource(arguments) => resource(project, arguments),
    }
}

fn wiring(project: &Project) -> anyhow::Result<ExitCode> {
    let files = fw_codegen::generate(&project.root, &project.manifest)?;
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

fn resource(project: &Project, arguments: &Arguments) -> anyhow::Result<ExitCode> {
    let default = format!("{}s", resource::snake(&arguments.name));
    let plural = arguments.plural.clone().unwrap_or(default);
    let resource = Resource {
        name: arguments.name.clone(),
        module: arguments.module.clone().unwrap_or_else(|| plural.clone()),
        plural,
        database: project
            .manifest
            .defaults()
            .database
            .unwrap_or(Database::Sqlite),
        is_public: arguments.public,
        fields: arguments.fields.clone(),
    };
    let date = jiff::Timestamp::now()
        .strftime("m%Y%m%d_%H%M%S")
        .to_string();
    let files = resource::add(&project.root, &project.manifest, &resource, &date)?;
    for file in files {
        println!("{}", file.display());
    }
    println!(
        "\nRessource disponible sur /{}/{}",
        resource.module, resource.plural
    );
    if resource.is_public {
        println!("Attention : chacun peut lire et modifier ces données sans se connecter");
    } else {
        println!("Lecture : personnes connectées. Écriture : rôle admin");
    }
    println!("Préparer la base : fw migrate\nLancer les tests : cargo test --workspace");
    Ok(ExitCode::SUCCESS)
}
