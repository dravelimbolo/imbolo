//! Commande `fw check`.

use std::process::{Command, ExitCode};
use std::thread;

use clap::{Args, ValueEnum};

use crate::client;
use crate::project::Project;

#[derive(Debug, Args)]
pub struct Arguments {
    /// Limite la vérification à ces contrôles, séparés par des virgules
    #[arg(long, value_enum, value_delimiter = ',', value_name = "CONTRÔLE")]
    only: Vec<Control>,
    /// Ignore ces contrôles, séparés par des virgules
    #[arg(long, value_enum, value_delimiter = ',', value_name = "CONTRÔLE")]
    skip: Vec<Control>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
enum Control {
    /// Mise en forme du code
    Format,
    /// Dépendances entre couches et modules, taille et complexité
    Architecture,
    /// Textes des pages traduits dans chaque langue du projet
    Traductions,
    /// Vulnérabilités et origine des dépendances
    Audit,
    /// Erreurs et avertissements de clippy
    Lint,
    /// Client séparé : types à jour, mise en forme, lint et tests
    Client,
    /// Tests, avec tous les processus lancés
    Tests,
}

impl Control {
    fn name(self) -> &'static str {
        match self {
            Self::Format => "Format",
            Self::Architecture => "Architecture",
            Self::Traductions => "Traductions",
            Self::Audit => "Audit",
            Self::Lint => "Lint",
            Self::Client => "Client",
            Self::Tests => "Tests",
        }
    }

    /// Rend l'explication de l'échec, prête à afficher.
    fn execute(self, project: &Project) -> Result<(), String> {
        match self {
            Self::Format => cargo(project, &["fmt", "--all", "--check"]),
            Self::Architecture => architecture(project),
            Self::Traductions => translations(project),
            Self::Audit => audit(project),
            Self::Lint => {
                let arguments = [
                    "clippy",
                    "--quiet",
                    "--workspace",
                    "--all-targets",
                    "--",
                    "-D",
                    "warnings",
                ];
                cargo(project, &arguments)
            }
            Self::Client => client::check(project).map_err(|error| format!("{error:#}")),
            Self::Tests => {
                let target = imbolo_evolve::target_directory(&project.root);
                let result = imbolo_evolve::verify(&project.root, &project.manifest, &target);
                result.map_err(|error| error.to_string())
            }
        }
    }
}

/// Exécute tous les contrôles, même après un échec. Le code de sortie vaut alors 1.
pub fn run(project: &Project, arguments: &Arguments) -> ExitCode {
    let is_selected = |control: &Control| {
        (arguments.only.is_empty() || arguments.only.contains(control))
            && !arguments.skip.contains(control)
            && (*control != Control::Client || project.manifest.client().is_some())
            && (*control != Control::Traductions || !project.manifest.languages().is_empty())
    };
    let (last, first): (Vec<_>, Vec<_>) = Control::value_variants()
        .iter()
        .copied()
        .filter(is_selected)
        .partition(|control| matches!(control, Control::Client | Control::Tests));
    if first.is_empty() && last.is_empty() {
        eprintln!("Aucun contrôle sélectionné");
        return ExitCode::from(2);
    }
    // Ces contrôles partagent le dossier de compilation du lint : ils passent après.
    let mut success = thread::scope(|scope| {
        let running: Vec<_> = first
            .into_iter()
            .map(|control| (control, scope.spawn(move || control.execute(project))))
            .collect();
        running
            .into_iter()
            .fold(true, |success, (control, thread)| {
                let result = thread
                    .join()
                    .unwrap_or_else(|_| Err("contrôle interrompu".to_owned()));
                report(control, result) && success
            })
    });
    for control in last {
        success &= report(control, control.execute(project));
    }
    if success {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn report(control: Control, result: Result<(), String>) -> bool {
    match result {
        Ok(()) => println!("{:<13} réussi", control.name()),
        Err(reason) => {
            println!("{:<13} échec", control.name());
            eprintln!("{}\n", reason.trim_end());
            return false;
        }
    }
    true
}

fn architecture(project: &Project) -> Result<(), String> {
    let violations =
        imbolo_arch::check(&project.root, &project.manifest).map_err(|error| error.to_string())?;
    if violations.is_empty() {
        return Ok(());
    }
    let lines: Vec<_> = violations.iter().map(ToString::to_string).collect();
    Err(lines.join("\n"))
}

fn translations(project: &Project) -> Result<(), String> {
    let missing = imbolo_codegen::untranslated(&project.root, &project.manifest)
        .map_err(|error| error.to_string())?;
    if missing.is_empty() {
        return Ok(());
    }
    let lines: Vec<_> = missing.iter().map(ToString::to_string).collect();
    Err(lines.join("\n"))
}

fn audit(project: &Project) -> Result<(), String> {
    let version = Command::new("cargo").args(["deny", "--version"]).output();
    if !version.is_ok_and(|output| output.status.success()) {
        return Err("cargo-deny est absent. L'installer avec : cargo install --locked cargo-deny\nPour ignorer ce contrôle : --skip audit".to_owned());
    }
    cargo(project, &["deny", "check", "advisories", "bans", "sources"])?;
    if project.manifest.client().is_none() {
        return Ok(());
    }
    client::npm(&project.root, &["audit"]).map_err(|error| format!("{error:#}"))
}

fn cargo(project: &Project, arguments: &[&str]) -> Result<(), String> {
    let output = Command::new("cargo")
        .args(arguments)
        .current_dir(&project.root)
        .output();
    let output = output.map_err(|error| format!("cargo : {error}"))?;
    if output.status.success() {
        return Ok(());
    }
    let text = [&output.stdout[..], &output.stderr[..]].concat();
    let text = String::from_utf8_lossy(&text);
    Err(imbolo_evolve::locate_templates(&project.root, &text))
}
