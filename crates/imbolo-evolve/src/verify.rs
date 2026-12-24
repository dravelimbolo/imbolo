//! Vérification identique avant et après une évolution.

use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;

use imbolo_manifest::Manifest;

use crate::git::require_success;
use crate::{EvolveError, Mode, Running, launch, locate_templates, plan};

/// Dossier de compilation du projet.
#[must_use]
pub fn target_directory(root: &Path) -> PathBuf {
    env::var_os("CARGO_TARGET_DIR").map_or_else(|| root.join("target"), |path| root.join(path))
}

/// Dossier de compilation réservé aux évolutions.
///
/// Cargo compare des dates sans distinguer deux copies d'un même projet. Un
/// dossier commun ferait passer le code de l'une pour celui de l'autre.
pub(crate) fn evolution_target(root: &Path) -> PathBuf {
    target_directory(root).join("fw-evolution")
}

/// Contrôle les règles, compile, lance tous les processus puis exécute les tests.
///
/// Les tests reçoivent l'adresse de l'application dans `BASE_URL` et un compte
/// administrateur dans `FW_ADMIN_EMAIL` et `FW_ADMIN_PASSWORD`.
///
/// # Errors
///
/// Renvoie la première étape en échec avec la fin de sa sortie.
pub fn verify(root: &Path, manifest: &Manifest, target: &Path) -> Result<(), EvolveError> {
    plan::ensure_healthy(root, manifest)?;
    build(root, target)?;
    let running = launch(root, manifest, target, &Mode::Test)?;
    cargo(root, target, &["test", "--workspace"], Some(&running))
}

/// Compile tous les processus.
///
/// # Errors
///
/// Renvoie la fin de la sortie du compilateur.
pub fn build(root: &Path, target: &Path) -> Result<(), EvolveError> {
    cargo(root, target, &["build", "--workspace"], None)
}

fn cargo(
    root: &Path,
    target: &Path,
    arguments: &[&str],
    running: Option<&Running>,
) -> Result<(), EvolveError> {
    let mut command = Command::new("cargo");
    command
        .current_dir(root)
        .args(arguments)
        .arg("--quiet")
        .env("CARGO_TARGET_DIR", target);
    command.env_remove("BASE_URL");
    if let Some(running) = running {
        command.env("BASE_URL", &running.base_url);
        if let Some(data) = running.data() {
            command.env("FW_DATA_DIR", data);
        }
        let administrator = running.administrator.iter();
        command.envs(administrator.flat_map(|account| account.environment()));
    }
    let output = command.output().map_err(EvolveError::io("cargo"))?;
    let result = require_success(&format!("cargo {}", arguments.join(" ")), &output);
    result.map_err(|error| match error {
        EvolveError::Command { command, output } => EvolveError::Command {
            command,
            output: locate_templates(root, &output),
        },
        error => error,
    })
}
