//! Point d'entrée de la commande `fw`.

mod brand;
mod client;
mod commands;
mod guide;
mod project;
mod recommendation;

use std::path::PathBuf;
use std::process::ExitCode;

use clap::{CommandFactory, FromArgMatches, Parser, Subcommand};

/// Code de sortie quand la commande n'a pas pu s'exécuter.
const EXECUTION_FAILURE: u8 = 2;

/// Arguments de la ligne de commande.
#[derive(Debug, Parser)]
#[command(name = "fw", version, arg_required_else_help = true)]
struct Cli {
    /// Dossier du projet [défaut : dossier courant ou parent contenant fw.toml]
    #[arg(long, global = true, value_name = "DOSSIER")]
    project: Option<PathBuf>,
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Crée un projet
    New(commands::new::Arguments),
    /// Explique une architecture ou une interface : avantages, contraintes et évolutions
    Explain(commands::explain::Arguments),
    /// Contrôle les règles d'architecture du projet
    Check(commands::check::Arguments),
    /// Génère du code sans jamais remplacer un fichier écrit à la main
    #[command(subcommand)]
    Generate(commands::generate::Target),
    /// Applique, consulte ou annule les migrations de base de données
    Migrate(commands::migrate::Arguments),
    /// Remplit les tables avec les exemples de chaque module
    Demo(commands::demo::Arguments),
    /// Crée un administrateur, ou rend administrateur un compte existant
    Superuser(commands::superuser::Arguments),
    /// Ajoute une fonction complète au projet
    #[command(subcommand)]
    Add(commands::add::Addition),
    /// Change l'apparence des écrans sans les modifier
    Theme(commands::theme::Arguments),
    /// Lance l'application et la recharge après chaque modification
    Serve(commands::serve::Arguments),
    /// Écrit la documentation OpenAPI de l'application et de ses services
    Openapi(commands::openapi::Arguments),
    /// Écrit l'inventaire des dépendances au format CycloneDX
    Sbom(commands::sbom::Arguments),
    /// Cherche les problèmes du projet et de l'environnement, sans rien modifier
    Doctor,
    /// Fait évoluer l'architecture du projet
    Evolve(commands::evolve::Arguments),
}

fn main() -> ExitCode {
    let about = format!(
        "{} : framework Rust multi-architecture",
        brand::FRAMEWORK_NAME
    );
    let matches = Cli::command().about(about).get_matches();
    let cli = Cli::from_arg_matches(&matches).unwrap_or_else(|error| error.exit());
    run(cli).unwrap_or_else(|error| {
        eprintln!("Erreur : {error:#}");
        ExitCode::from(EXECUTION_FAILURE)
    })
}

fn run(cli: Cli) -> anyhow::Result<ExitCode> {
    let project = || project::Project::open(cli.project.as_deref());
    match cli.command {
        Command::New(arguments) => commands::new::run(arguments),
        Command::Explain(arguments) => Ok(commands::explain::run(&arguments)),
        Command::Check(arguments) => Ok(commands::check::run(&project()?, &arguments)),
        Command::Generate(target) => commands::generate::run(&project()?, &target),
        Command::Migrate(arguments) => commands::migrate::run(&project()?, arguments),
        Command::Demo(arguments) => commands::demo::run(&project()?, arguments),
        Command::Superuser(arguments) => commands::superuser::run(&project()?, arguments),
        Command::Add(addition) => commands::add::run(&project()?, &addition),
        Command::Theme(arguments) => commands::theme::run(&project()?, &arguments),
        Command::Serve(arguments) => commands::serve::run(project()?, &arguments),
        Command::Openapi(arguments) => commands::openapi::run(&project()?, &arguments),
        Command::Sbom(arguments) => commands::sbom::run(cli.project.as_deref(), &arguments),
        Command::Doctor => Ok(commands::doctor::run(cli.project.as_deref())),
        Command::Evolve(arguments) => commands::evolve::run(&project()?, arguments),
    }
}
