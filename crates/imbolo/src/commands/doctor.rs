//! Commande `fw doctor`.

use std::env;
use std::path::Path;
use std::process::{Command, ExitCode};

use imbolo_codegen::{Changes, Contract, IDENTITY_MODULE};
use imbolo_manifest::Database;

use crate::project::Project;

/// Version de Rust exigée par les crates du framework.
const MINIMUM_RUST: (u32, u32) = (1, 100);

struct Diagnosis {
    subject: String,
    /// Problème et correction, ou `None` si tout va bien.
    problem: Option<(String, &'static str)>,
}

impl Diagnosis {
    fn new(subject: &str, problem: Option<(String, &'static str)>) -> Self {
        Self {
            subject: subject.to_owned(),
            problem,
        }
    }
}

/// Affiche chaque diagnostic. Le code de sortie vaut 1 s'il reste un problème.
pub fn run(directory: Option<&Path>) -> ExitCode {
    let mut diagnoses = environment();
    match Project::open(directory) {
        Ok(project) => diagnoses.extend(inspect(&project)),
        Err(error) => diagnoses.push(Diagnosis::new(
            "Projet",
            Some((
                format!("{error:#}"),
                "corriger fw.toml, ou créer un projet avec : fw new <projet>",
            )),
        )),
    }
    let mut problems = 0;
    for Diagnosis { subject, problem } in diagnoses {
        match problem {
            None => println!("{subject:<22} correct"),
            Some((problem, solution)) => {
                problems += 1;
                println!(
                    "{subject:<22} problème : {problem}\n{:<22} solution : {solution}",
                    ""
                );
            }
        }
    }
    if problems == 0 {
        println!("\nAucun problème trouvé");
        return ExitCode::SUCCESS;
    }
    println!("\n{problems} problème(s) trouvé(s)");
    ExitCode::FAILURE
}

fn environment() -> Vec<Diagnosis> {
    let tools: [(&str, &[&str], &'static str); 4] = [
        (
            "Git",
            &["git", "--version"],
            "installer Git, nécessaire à fw evolve",
        ),
        (
            "rustfmt",
            &["rustfmt", "--version"],
            "rustup component add rustfmt",
        ),
        (
            "clippy",
            &["cargo", "clippy", "--version"],
            "rustup component add clippy",
        ),
        (
            "cargo-deny",
            &["cargo", "deny", "--version"],
            "cargo install --locked cargo-deny",
        ),
    ];
    let tools = tools.into_iter().map(|(subject, command, solution)| {
        let missing = version(command).is_none();
        Diagnosis::new(
            subject,
            missing.then(|| ("outil absent".to_owned(), solution)),
        )
    });
    std::iter::once(rust()).chain(tools).collect()
}

fn version(command: &[&str]) -> Option<String> {
    let output = Command::new(command[0]).args(&command[1..]).output().ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).into_owned())
}

fn rust() -> Diagnosis {
    let problem = match version(&["rustc", "--version"]) {
        None => Some((
            "rustc absent".to_owned(),
            "installer Rust depuis https://rustup.rs",
        )),
        Some(text) if parse_version(&text).is_some_and(|found| found >= MINIMUM_RUST) => None,
        Some(text) => Some((
            format!("{} trop ancien", text.trim()),
            "rustup update stable",
        )),
    };
    Diagnosis::new("Rust", problem)
}

/// Lit `rustc 1.100.1 (…)`.
fn parse_version(text: &str) -> Option<(u32, u32)> {
    let mut numbers = text.split_whitespace().nth(1)?.split('.');
    Some((numbers.next()?.parse().ok()?, numbers.next()?.parse().ok()?))
}

fn inspect(project: &Project) -> Vec<Diagnosis> {
    let mut diagnoses = vec![repository(project), wiring(project), architecture(project)];
    diagnoses.extend(journal(project));
    if project.manifest.client().is_some() {
        diagnoses.extend([node(), packages(project)]);
    }
    for (name, module) in project.manifest.modules() {
        if let Some(database) = module.database {
            diagnoses.push(database_url(name, database));
        }
    }
    diagnoses
}

/// Versions acceptées par les outils du client, comme dans `client/package.json`.
fn accepts_node((major, minor): (u32, u32)) -> bool {
    match major {
        22 => minor >= 23,
        24 => minor >= 15,
        _ => major >= 26,
    }
}

fn node() -> Diagnosis {
    let solution = "installer Node 24 depuis https://nodejs.org, ou avec nvm install 24";
    let text = version(&["node", "--version"]);
    // `node --version` rend `v24.15.0`, sans nom devant.
    let found = text
        .as_deref()
        .map(|text| format!("node {}", text.trim_start_matches('v')));
    let problem = match found.as_deref().and_then(parse_version) {
        Some(version) if accepts_node(version) => None,
        Some((major, minor)) => Some((format!("version {major}.{minor} non acceptée"), solution)),
        None => Some(("node absent".to_owned(), solution)),
    };
    Diagnosis::new("Node", problem)
}

fn packages(project: &Project) -> Diagnosis {
    let is_missing = !crate::client::is_installed(&project.root);
    let problem = is_missing.then(|| ("outils non installés".to_owned(), crate::client::INSTALL));
    Diagnosis::new("Client", problem)
}

fn repository(project: &Project) -> Diagnosis {
    let git = Command::new("git")
        .args(["rev-parse", "--verify", "HEAD"])
        .current_dir(&project.root)
        .output();
    let has_commit = git.is_ok_and(|output| output.status.success());
    let problem = (!has_commit).then(|| {
        let solution = "git init, puis git add --all et git commit";
        ("aucun commit, fw evolve en a besoin".to_owned(), solution)
    });
    Diagnosis::new("Dépôt Git", problem)
}

fn wiring(project: &Project) -> Diagnosis {
    let files = imbolo_codegen::generate(&project.root, &project.manifest);
    let problem = match files.and_then(|files| Changes::compute(&project.root, files)) {
        Ok(changes) if changes.actions().is_empty() => None,
        Ok(_) => Some(("câblage périmé".to_owned(), "fw generate wiring")),
        Err(error) => {
            let solution = "corriger l'erreur, ou reprendre le fichier avec git restore";
            Some((error.to_string(), solution))
        }
    };
    Diagnosis::new("Câblage", problem)
}

fn architecture(project: &Project) -> Diagnosis {
    let problem = match imbolo_arch::check(&project.root, &project.manifest) {
        Ok(violations) if violations.is_empty() => None,
        Ok(violations) => Some((
            format!("{} règle(s) enfreinte(s)", violations.len()),
            "voir le détail avec : fw check --only architecture",
        )),
        Err(error) => Some((error.to_string(), "corriger le fichier indiqué")),
    };
    Diagnosis::new("Architecture", problem)
}

/// Un module de comptes créé avant le journal ne reçoit pas les actions.
fn journal(project: &Project) -> Option<Diagnosis> {
    if !project.manifest.modules().contains_key(IDENTITY_MODULE) {
        return None;
    }
    // Un contrat illisible est déjà signalé par le câblage.
    let contract = Contract::load(&project.root, IDENTITY_MODULE).ok()?;
    let problem = (!contract.has_journal()).then(|| {
        (
            "le contrat auth ne reçoit pas les actions".to_owned(),
            "ajouter la fonction note, décrite dans docs/administration.md, puis fw generate wiring",
        )
    });
    Some(Diagnosis::new("Journal", problem))
}

/// Contrôle la présence de l'adresse et son type. Sa valeur n'est jamais affichée.
fn database_url(module: &str, database: Database) -> Diagnosis {
    let variable = format!("FW_{}_DATABASE_URL", module.to_uppercase());
    let prefix = match database {
        Database::Sqlite => "sqlite:",
        Database::Postgres => "postgres",
        Database::Mysql => "mysql:",
        Database::Mongodb => "mongodb",
    };
    let problem = match env::var(&variable) {
        Ok(url) if url.starts_with(prefix) => None,
        Ok(_) => Some((
            format!("{variable} ne désigne pas une base {}", database.as_str()),
            "corriger l'adresse, ou modules.<nom>.database dans fw.toml",
        )),
        Err(_) if database == Database::Sqlite => None,
        Err(_) => Some((
            format!("{variable} absente"),
            "définir l'adresse de la base",
        )),
    };
    Diagnosis::new(&format!("Base de {module}"), problem)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lit_la_version_de_rust() {
        assert_eq!(
            parse_version("rustc 1.100.1 (20ddd0171 2026-11-25)"),
            Some((1, 100))
        );
        assert_eq!(parse_version("rustc 1.101.0-nightly"), Some((1, 101)));
        assert_eq!(parse_version("autre"), None);
    }
}
