//! Commande `fw new`.

use std::env;
use std::io::IsTerminal;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};

use anyhow::{Context, bail};
use clap::{Args, ValueEnum};
use fw_manifest::{CodeStyle, Database};
use fw_scaffold::{Options, RuntimeSource, validate_name};
use inquire::validator::Validation;
use inquire::{Select, Text};

#[derive(Debug, Args)]
pub struct Arguments {
    /// Nom du projet, qui devient celui de son dossier
    name: Option<String>,
    /// Base de données proposée aux modules
    #[arg(long, value_enum)]
    database: Option<DatabaseChoice>,
    /// Organisation du code [défaut : hexagonal]
    #[arg(long, value_enum)]
    code: Option<CodeChoice>,
    /// Ne pose aucune question : le nom est obligatoire, la base vaut sqlite par défaut
    #[arg(long)]
    no_input: bool,
    /// Dossier local contenant les crates du framework
    #[arg(long, value_name = "DOSSIER")]
    runtime: Option<PathBuf>,
    /// N'initialise pas de dépôt Git
    #[arg(long)]
    no_git: bool,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum CodeChoice {
    NTiers,
    Hexagonal,
}

impl From<CodeChoice> for CodeStyle {
    fn from(choice: CodeChoice) -> Self {
        match choice {
            CodeChoice::NTiers => Self::NTiers,
            CodeChoice::Hexagonal => Self::Hexagonal,
        }
    }
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum DatabaseChoice {
    Sqlite,
    Postgres,
    Mysql,
}

impl From<DatabaseChoice> for Database {
    fn from(choice: DatabaseChoice) -> Self {
        match choice {
            DatabaseChoice::Sqlite => Self::Sqlite,
            DatabaseChoice::Postgres => Self::Postgres,
            DatabaseChoice::Mysql => Self::Mysql,
        }
    }
}

/// Les questions ne remplissent que les réponses absentes de la commande.
/// Les deux modes aboutissent donc aux mêmes options.
pub fn run(arguments: Arguments) -> anyhow::Result<ExitCode> {
    let interactive = !arguments.no_input && std::io::stdin().is_terminal();
    let name = match arguments.name {
        Some(name) => name,
        None if interactive => ask_name()?,
        None => bail!("indiquer le nom du projet : fw new <projet>"),
    };
    let database = match arguments.database {
        Some(database) => database.into(),
        None if interactive => ask_database()?,
        None => Database::Sqlite,
    };
    let runtime = runtime(arguments.runtime)?;
    let destination = PathBuf::from(&name);
    let options = Options {
        name,
        code: arguments.code.map_or(CodeStyle::Hexagonal, Into::into),
        database,
        runtime,
    };
    fw_scaffold::create(&destination, &options)?;
    println!("Projet créé dans {}", destination.display());
    if !arguments.no_git {
        initialize_git(&destination);
    }
    println!("\nPour continuer :\n  cd {}\n  cargo run", options.name);
    Ok(ExitCode::SUCCESS)
}

fn ask_name() -> anyhow::Result<String> {
    let check = |name: &str| {
        Ok(match validate_name(name) {
            Ok(()) => Validation::Valid,
            Err(reason) => Validation::Invalid(reason.into()),
        })
    };
    let question = Text::new("Nom du projet").with_validator(check);
    question.prompt().context("création abandonnée")
}

fn ask_database() -> anyhow::Result<Database> {
    let names = Database::ALL.map(Database::as_str).to_vec();
    let question = Select::new("Base de données", names).with_help_message(
        "sqlite : aucun serveur à installer. Flèches pour choisir, Entrée pour valider",
    );
    let index = question.raw_prompt().context("création abandonnée")?.index;
    Ok(Database::ALL[index])
}

/// Préfère la copie demandée, puis celle d'où vient l'outil, puis la version publiée.
fn runtime(requested: Option<PathBuf>) -> anyhow::Result<RuntimeSource> {
    let bundled = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let is_requested = requested.is_some();
    let path = requested.unwrap_or(bundled);
    if path.join("fw-runtime/Cargo.toml").is_file() {
        let path = path
            .canonicalize()
            .context("dossier du runtime illisible")?;
        return Ok(RuntimeSource::Path(path));
    }
    if is_requested {
        bail!("{} ne contient pas fw-runtime", path.display());
    }
    Ok(RuntimeSource::Git {
        url: env!("CARGO_PKG_REPOSITORY").to_owned(),
        tag: concat!("v", env!("CARGO_PKG_VERSION")).to_owned(),
    })
}

/// Un projet créé dans un dépôt existant y reste. L'absence de Git n'est pas bloquante.
fn initialize_git(directory: &Path) {
    let git = |arguments: &[&str]| {
        let mut command = Command::new("git");
        command.args(arguments).current_dir(directory);
        command.stdout(Stdio::null()).stderr(Stdio::null());
        command.status().is_ok_and(|status| status.success())
    };
    if !git(&["rev-parse", "--is-inside-work-tree"]) && !git(&["init", "--quiet"]) {
        eprintln!("Dépôt Git non initialisé : fw evolve en aura besoin");
    }
}
