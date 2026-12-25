//! Commande `fw add module`.

use std::io::IsTerminal;
use std::path::Path;
use std::process::{Command, ExitCode};

use anyhow::{Context, bail};
use clap::Args;
use imbolo_manifest::Manifest;
use imbolo_scaffold::shared::SharedModule;
use inquire::Confirm;

use crate::client;
use crate::project::Project;

#[derive(Debug, Args)]
pub struct Arguments {
    /// Projet fw qui contient le module : dossier, ou adresse Git en https ou ssh
    source: String,
    /// Module à prendre, si le projet en contient plusieurs
    #[arg(long, value_name = "NOM")]
    module: Option<String>,
    /// Tag, branche ou commit du dépôt Git
    #[arg(long, value_name = "VERSION")]
    version: Option<String>,
    /// Installe sans poser de question
    #[arg(long)]
    yes: bool,
}

/// Module lu, avec le commit dont il vient.
struct Found {
    module: SharedModule,
    commit: Option<String>,
}

fn git(directory: &Path, arguments: &[&str]) -> anyhow::Result<String> {
    let mut command = Command::new("git");
    command.current_dir(directory).args(arguments);
    if !std::io::stdin().is_terminal() {
        // Sans terminal, une demande de mot de passe bloquerait la commande.
        command.env("GIT_TERMINAL_PROMPT", "0");
    }
    let output = command.output().context("git est introuvable")?;
    if !output.status.success() {
        bail!("{}", String::from_utf8_lossy(&output.stderr).trim());
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
}

fn find(arguments: &Arguments) -> anyhow::Result<Found> {
    let (source, wanted) = (&arguments.source, arguments.module.as_deref());
    if Path::new(source).is_dir() {
        if arguments.version.is_some() {
            bail!("--version s'emploie avec une adresse Git");
        }
        let module = SharedModule::read(Path::new(source), wanted)?;
        return Ok(Found {
            module,
            commit: None,
        });
    }
    let schemes = ["https://", "ssh://", "git@", "file://"];
    if !schemes.iter().any(|scheme| source.starts_with(scheme)) {
        bail!("{source} n'est ni un dossier, ni une adresse Git en https ou ssh");
    }
    let version = arguments.version.as_deref().unwrap_or("HEAD");
    if version.starts_with('-') || version.contains(':') {
        bail!("version invalide : {version}");
    }
    let copy = tempfile::tempdir().context("copie du dépôt")?;
    git(copy.path(), &["init", "--quiet"])?;
    let fetch = [
        "fetch",
        "--quiet",
        "--depth",
        "1",
        "--no-recurse-submodules",
    ];
    git(
        copy.path(),
        &[&fetch[..], &["--", source, version]].concat(),
    )?;
    git(copy.path(), &["checkout", "--quiet", "FETCH_HEAD"])?;
    Ok(Found {
        commit: Some(git(copy.path(), &["rev-parse", "HEAD"])?),
        module: SharedModule::read(copy.path(), wanted)?,
    })
}

/// Montre tout ce que l'installation apporte.
fn show(found: &Found, source: &str, manifest: &Manifest) {
    let module = &found.module;
    println!("Module {}, pris dans {source}", module.name());
    if let Some(commit) = &found.commit {
        println!("Commit : {commit}");
    }
    let content = module.content();
    let lists = [
        ("Ressources", &content.resources),
        ("Appelle les modules", &content.depends_on),
        ("Écoute les modules", &content.listens_to),
    ];
    for (title, names) in lists.into_iter().filter(|(_, names)| !names.is_empty()) {
        println!("{title} : {}", names.join(", "));
    }
    if let Some(database) = manifest.modules()[module.name()].database {
        println!("Base de données : {}", database.as_str());
    }
    println!("\nFichiers ajoutés :");
    for (path, text) in module.files() {
        println!("  {} ({} lignes)", path.display(), text.lines().count());
    }
    for path in module.screens(manifest) {
        println!("  {} (créé par fw)", path.display());
    }
    println!("\nCrates employées :");
    for name in module.framework() {
        println!("  {name}, fournie par fw");
    }
    for (name, version) in module.crates() {
        println!("  {name} {version}");
    }
    let public: Vec<_> = module
        .files()
        .iter()
        .filter(|(_, text)| is_public(text))
        .collect();
    if !public.is_empty() {
        println!("\nAttention : ces fichiers ouvrent des adresses à tous, sans compte :");
        for (path, _) in public {
            println!("  {}", path.display());
        }
    }
    println!("\nModifiés aussi : fw.toml, Cargo.toml, Cargo.lock et les fichiers générés.");
    if module.has_build_script() {
        println!("Attention : ce module exécute un programme pendant la compilation.");
    }
    println!("Le projet est compilé après la copie. Installer seulement un code de confiance.");
}

/// Vrai si le code déclare une adresse ouverte à tous.
fn is_public(text: &str) -> bool {
    text.lines()
        .map(|line| line.split("//").next().unwrap_or_default())
        .any(|line| line.contains("Public"))
}

fn accept(arguments: &Arguments, commit: Option<&str>) -> anyhow::Result<bool> {
    if arguments.yes {
        return Ok(true);
    }
    if std::io::stdin().is_terminal() {
        let question = Confirm::new("Installer ce module ?").with_default(false);
        return Ok(question.prompt()?);
    }
    let version = commit.map_or_else(String::new, |commit| format!("--version {commit} "));
    bail!("rien n'a été installé : relire ce contenu, puis ajouter {version}--yes");
}

pub fn run(project: &Project, arguments: &Arguments) -> anyhow::Result<ExitCode> {
    let found = find(arguments)?;
    let changed = found.module.fit(&project.root, &project.manifest)?;
    show(&found, &arguments.source, &changed);
    if found.module.lacks_accounts(&project.manifest) {
        println!("Ses URL réservées à un rôle resteront fermées sans comptes : fw add auth");
    }
    if !accept(arguments, found.commit.as_deref())? {
        println!("Rien n'a été installé.");
        return Ok(ExitCode::SUCCESS);
    }
    // Ctrl+C arrête la compilation, pas fw : il lui reste à remettre le projet en état.
    ctrlc::set_handler(|| ()).context("gestion de Ctrl+C")?;
    println!("\nCompilation...");
    let root = &project.root;
    let files = found.module.install(root, &project.manifest, |manifest| {
        let violations = imbolo_arch::check(root, manifest).map_err(|error| error.to_string())?;
        if !violations.is_empty() {
            let lines: Vec<_> = violations.iter().map(ToString::to_string).collect();
            return Err(lines.join("\n"));
        }
        let target = imbolo_evolve::target_directory(root);
        imbolo_evolve::build(root, &target).map_err(|error| error.to_string())
    })?;
    client::format(root, &files);
    println!("Module {} installé.", found.module.name());
    println!("Vérifier le projet : fw check");
    if found.module.content().database.is_some() {
        println!("Préparer la base : fw migrate");
    }
    if project.manifest.client().is_some() {
        println!("Mettre le client à jour : fw generate client");
    }
    Ok(ExitCode::SUCCESS)
}
