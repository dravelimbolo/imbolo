//! Client séparé du projet, dans le dossier `client`.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, bail};
use imbolo_evolve::Mode;
use serde_json::Value;

use crate::project::Project;

const DOCUMENT: &str = "client/openapi.json";
/// Une ligne à lancer quand les outils du client manquent.
pub const INSTALL: &str = "npm ci --prefix client";

/// Étapes qui suivent la création d'un client.
pub const NEXT_STEPS: &str = "  npm ci --prefix client
  fw generate client
  fw serve
  npm run dev --prefix client, dans un second terminal
Écrans disponibles sur http://localhost:5173/app/";

/// Lance l'application sans joindre aucune base et lit la description de ses URL.
pub fn describe(project: &Project) -> anyhow::Result<String> {
    let target = imbolo_evolve::target_directory(&project.root);
    imbolo_evolve::build(&project.root, &target)?;
    let running = imbolo_evolve::launch(
        &project.root,
        &project.manifest,
        &target,
        &Mode::Description,
    )?;
    Ok(running.get("/openapi.json")?)
}

/// Une clé par ligne : une modification de l'API se relit facilement dans Git.
fn readable(document: &str) -> anyhow::Result<String> {
    let document: Value = serde_json::from_str(document).context("lecture de la description")?;
    Ok(serde_json::to_string_pretty(&document)? + "\n")
}

/// Met la description à jour. Rend `false` si elle l'était déjà.
pub fn update(project: &Project) -> anyhow::Result<bool> {
    let current = readable(&describe(project)?)?;
    let path = imbolo_codegen::resolve(&project.root, Path::new(DOCUMENT))?;
    if fs::read_to_string(&path).is_ok_and(|known| known == current) {
        return Ok(false);
    }
    fs::write(&path, current).with_context(|| format!("écriture de {DOCUMENT}"))?;
    Ok(true)
}

pub fn is_installed(root: &Path) -> bool {
    root.join("client/node_modules").is_dir()
}

/// Exécute un script du client et rend son explication en cas d'échec.
pub fn npm(root: &Path, arguments: &[&str]) -> anyhow::Result<()> {
    if !is_installed(root) {
        bail!("les outils du client ne sont pas installés : {INSTALL}");
    }
    let output = Command::new("npm")
        .args(arguments)
        .current_dir(root.join("client"))
        .output()
        .context("npm est introuvable : installer Node depuis https://nodejs.org")?;
    if output.status.success() {
        return Ok(());
    }
    let text = [output.stdout, output.stderr].concat();
    bail!("{}", String::from_utf8_lossy(&text).trim().to_owned())
}

/// Vérifie la description, les types, la mise en forme et les tests du client.
pub fn check(project: &Project) -> anyhow::Result<()> {
    let known = fs::read_to_string(project.root.join(DOCUMENT)).unwrap_or_default();
    if readable(&describe(project)?)? != known {
        bail!("{DOCUMENT} ne correspond plus à l'API : fw generate client");
    }
    npm(&project.root, &["run", "--silent", "check"])
}

/// Met en forme les fichiers que `fw` vient de créer, si les outils sont installés.
pub fn format(root: &Path, files: &[PathBuf]) {
    let names = files
        .iter()
        .filter_map(|path| path.strip_prefix("client").ok());
    let names: Vec<_> = names
        .filter(|path| path.starts_with("src/pages"))
        .filter_map(Path::to_str)
        .collect();
    if names.is_empty() || !is_installed(root) {
        return;
    }
    let arguments = [&["exec", "--no", "--", "prettier", "--write"], &names[..]].concat();
    if let Err(error) = npm(root, &arguments) {
        eprintln!("mise en forme du client : {error:#}");
    }
}
