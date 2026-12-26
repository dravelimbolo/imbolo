//! Commande `fw new`.

use std::env;
use std::io::IsTerminal;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};

use anyhow::{Context, bail};
use clap::{Args, ValueEnum};
use imbolo_manifest::{Database, InterfaceKind, TemplateSyntax, Theme};
use imbolo_scaffold::{Options, RuntimeSource, validate_name};
use inquire::validator::Validation;
use inquire::{Select, Text};

/// Présent dans tout dossier qui contient les crates du framework.
const RUNTIME_MANIFEST: &str = "imbolo-runtime/Cargo.toml";

const ADMINISTERED: &str = "  fw migrate      prépare la base de données\n\
    \x20 fw superuser    crée le premier administrateur\n\
    \x20 cargo run       lance l'application\n\n\
    L'espace d'administration est sur /administration";

#[derive(Debug, Args)]
pub struct Arguments {
    /// Nom du projet, qui devient celui de son dossier
    name: Option<String>,
    /// Base de données proposée aux modules
    #[arg(long, value_enum)]
    database: Option<DatabaseChoice>,
    /// Écrans fournis avec le projet [défaut : serveur]
    #[arg(long, value_enum)]
    interface: Option<super::interface::Choice>,
    /// Apparence des écrans [défaut : riviere]
    #[arg(long, value_enum, value_name = "NOM")]
    theme: Option<super::theme::Choice>,
    /// Syntaxe des pages du serveur : askama, proche de Twig, ou vue [défaut : askama]
    #[arg(long, value_enum)]
    gabarits: Option<SyntaxChoice>,
    /// Crée le projet sans comptes ni espace d'administration
    #[arg(long)]
    no_auth: bool,
    #[command(flatten)]
    architecture: super::architecture::Preferences,
    /// Ne pose aucune question : le nom est obligatoire, les autres réponses ont une valeur par défaut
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
enum SyntaxChoice {
    /// Proche de Twig et de Jinja
    Askama,
    /// Balises et directives de Vue, sans JavaScript dans le navigateur
    Vue,
}

impl From<SyntaxChoice> for TemplateSyntax {
    fn from(choice: SyntaxChoice) -> Self {
        match choice {
            SyntaxChoice::Askama => Self::Askama,
            SyntaxChoice::Vue => Self::Vue,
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
    let (code, deployment) = arguments.architecture.choose(interactive)?;
    let database = match arguments.database {
        Some(database) => database.into(),
        None if interactive => ask_database()?,
        None => Database::Sqlite,
    };
    let interface = match arguments.interface {
        Some(choice) => choice.0,
        None if interactive => super::interface::ask()?.0,
        None => Some(InterfaceKind::Server),
    };
    let theme = match (arguments.theme, interface) {
        (Some(_), None) => bail!("--theme demande des écrans : retirer --interface aucun"),
        (Some(choice), Some(_)) => choice.0,
        (None, Some(_)) if interactive => super::theme::ask()?,
        (None, _) => Theme::default(),
    };
    let has_pages = interface == Some(InterfaceKind::Server);
    let syntax = match arguments.gabarits {
        Some(_) if !has_pages => bail!("--gabarits demande --interface serveur"),
        Some(choice) => choice.into(),
        None if has_pages && interactive => ask_syntax()?,
        None => TemplateSyntax::default(),
    };
    let runtime = runtime(arguments.runtime)?;
    let destination = PathBuf::from(&name);
    let options = Options {
        name,
        code,
        deployment,
        database,
        interface,
        has_accounts: !arguments.no_auth,
        theme,
        syntax,
        runtime,
    };
    let has_client = options.interface.is_some_and(|kind| kind.is_client());
    imbolo_scaffold::create(&destination, &options)?;
    println!("Projet créé dans {}", destination.display());
    if !arguments.no_git {
        initialize_git(&destination);
    }
    println!("\nPour continuer :\n  cd {}", options.name);
    if has_client {
        println!("{}", crate::client::NEXT_STEPS);
    } else if options.administered() {
        println!("{ADMINISTERED}");
    } else {
        println!("  cargo run");
    }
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

fn ask_syntax() -> anyhow::Result<TemplateSyntax> {
    let labels = vec![
        "askama : proche de Twig et de Jinja",
        "vue : balises et directives de Vue, sans JavaScript dans le navigateur",
    ];
    let question = Select::new("Syntaxe des pages", labels);
    let index = question.raw_prompt().context("création abandonnée")?.index;
    Ok(TemplateSyntax::ALL[index])
}

fn ask_database() -> anyhow::Result<Database> {
    let names = Database::RELATIONAL.map(Database::as_str).to_vec();
    let question = Select::new("Base de données", names).with_help_message(
        "sqlite : aucun serveur à installer. Flèches pour choisir, Entrée pour valider",
    );
    let index = question.raw_prompt().context("création abandonnée")?.index;
    Ok(Database::RELATIONAL[index])
}

/// Préfère la copie demandée, puis le clone d'où vient l'outil, puis la version publiée.
fn runtime(requested: Option<PathBuf>) -> anyhow::Result<RuntimeSource> {
    let Some(directory) = requested else {
        let bundled = local_crates(Path::new(env!("CARGO_MANIFEST_DIR")));
        return bundled.map_or_else(
            || {
                Ok(RuntimeSource::Published(
                    env!("CARGO_PKG_VERSION").to_owned(),
                ))
            },
            |path| existing(&path),
        );
    };
    if !directory.join(RUNTIME_MANIFEST).is_file() {
        bail!("{} ne contient pas imbolo-runtime", directory.display());
    }
    existing(&directory)
}

fn existing(directory: &Path) -> anyhow::Result<RuntimeSource> {
    let path = directory.canonicalize();
    Ok(RuntimeSource::Path(
        path.context("dossier du runtime illisible")?,
    ))
}

/// Crates voisines de l'outil, sauf dans le cache de Cargo : il peut être vidé à tout moment.
fn local_crates(package: &Path) -> Option<PathBuf> {
    let crates = package.parent()?;
    let is_cached = package
        .ancestors()
        .any(|directory| directory.join(".cargo-ok").exists());
    (!is_cached && crates.join(RUNTIME_MANIFEST).is_file()).then(|| crates.to_owned())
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

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use std::fs;

    use super::*;

    #[test]
    fn le_cache_de_cargo_n_est_pas_un_clone() {
        let root = tempfile::tempdir().unwrap();
        let crates = root.path().join("crates");
        let package = crates.join("imbolo");
        fs::create_dir_all(crates.join("imbolo-runtime")).unwrap();
        fs::create_dir_all(&package).unwrap();
        assert_eq!(local_crates(&package), None);

        fs::write(crates.join(RUNTIME_MANIFEST), "").unwrap();
        assert_eq!(local_crates(&package), Some(crates));

        fs::write(root.path().join(".cargo-ok"), "").unwrap();
        assert_eq!(local_crates(&package), None);
    }
}
