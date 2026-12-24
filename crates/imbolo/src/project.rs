//! Recherche et ouverture du projet courant.

use std::path::{Path, PathBuf};
use std::{env, fs};

use anyhow::{Context, bail};
use imbolo_manifest::{FILE_NAME, Manifest};

/// Projet sur lequel porte la commande.
pub struct Project {
    pub root: PathBuf,
    pub manifest: Manifest,
}

impl Project {
    /// Ouvre le dossier indiqué, sinon remonte depuis le dossier courant.
    pub fn open(directory: Option<&Path>) -> anyhow::Result<Self> {
        let root = match directory {
            Some(directory) => directory.to_owned(),
            None => find_root(&env::current_dir().context("dossier courant inaccessible")?)?,
        };
        let path = root.join(FILE_NAME);
        let text = fs::read_to_string(&path)
            .with_context(|| format!("lecture impossible de {}", path.display()))?;
        let manifest = Manifest::parse(&text)?;
        Ok(Self { root, manifest })
    }
}

fn find_root(start: &Path) -> anyhow::Result<PathBuf> {
    match start
        .ancestors()
        .find(|directory| directory.join(FILE_NAME).is_file())
    {
        Some(root) => Ok(root.to_owned()),
        None => bail!(
            "aucun {FILE_NAME} dans {} ni dans ses parents ; se placer dans un projet ou utiliser --project",
            start.display()
        ),
    }
}
