//! Registre des empreintes.

use std::collections::BTreeMap;
use std::io::{ErrorKind, Write};
use std::path::{Component, Path, PathBuf};
use std::{fmt::Write as _, fs};

use sha2::{Digest, Sha256};
use toml_edit::{DocumentMut, Item, Table, value};

use crate::CodegenError;

/// Emplacement du registre dans un projet.
pub const LEDGER_PATH: &str = ".fw/generated.toml";
const HEADER: &str = "# Empreintes des fichiers générés. À versionner, ne pas modifier.\n";

/// Empreintes des fichiers écrits par l'outil.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Ledger {
    files: BTreeMap<PathBuf, String>,
}

impl Ledger {
    /// Lit le registre d'un projet. Son absence équivaut à un registre vide.
    ///
    /// # Errors
    ///
    /// Renvoie une erreur si le registre est illisible ou invalide.
    pub fn load(root: &Path) -> Result<Self, CodegenError> {
        let Some(bytes) = read(root, Path::new(LEDGER_PATH))? else {
            return Ok(Self::default());
        };
        let invalid = |message: &str| CodegenError::Ledger(message.to_owned());
        let text = String::from_utf8(bytes).map_err(|_| invalid("texte non UTF-8"))?;
        let document: DocumentMut = text
            .parse()
            .map_err(|e: toml_edit::TomlError| invalid(e.message()))?;
        let table = document.get("files").and_then(Item::as_table);
        let table = table.ok_or_else(|| invalid("table files absente"))?;
        let mut files = BTreeMap::new();
        for (path, item) in table {
            let hash = item.as_str().ok_or_else(|| invalid("empreinte absente"))?;
            files.insert(safe(Path::new(path))?.to_owned(), hash.to_owned());
        }
        Ok(Self { files })
    }

    /// Indique si ce fichier est généré.
    #[must_use]
    pub fn contains(&self, path: &Path) -> bool {
        self.files.contains_key(path)
    }

    pub(crate) fn hash_of(&self, path: &Path) -> Option<&str> {
        self.files.get(path).map(String::as_str)
    }

    pub(crate) fn paths(&self) -> impl Iterator<Item = &PathBuf> {
        self.files.keys()
    }

    pub(crate) fn record(&mut self, path: PathBuf, content: &[u8]) {
        self.files.insert(path, hash(content));
    }

    pub(crate) fn forget(&mut self, path: &Path) {
        self.files.remove(path);
    }

    pub(crate) fn save(&self, root: &Path) -> Result<(), CodegenError> {
        let mut table = Table::new();
        for (path, hash) in &self.files {
            table.insert(&path.to_string_lossy(), value(hash));
        }
        let mut document = DocumentMut::new();
        document.insert("files", Item::Table(table));
        write(
            root,
            Path::new(LEDGER_PATH),
            format!("{HEADER}\n{document}").as_bytes(),
        )
    }
}

pub(crate) fn hash(content: &[u8]) -> String {
    Sha256::digest(content)
        .iter()
        .fold(String::new(), |mut text, byte| {
            let _ = write!(text, "{byte:02x}");
            text
        })
}

/// Refuse un chemin absolu ou remontant hors du projet.
pub(crate) fn safe(path: &Path) -> Result<&Path, CodegenError> {
    let inside = path
        .components()
        .all(|part| matches!(part, Component::Normal(_)));
    if inside && path.file_name().is_some() {
        Ok(path)
    } else {
        Err(CodegenError::UnsafePath(path.to_owned()))
    }
}

/// Emplacement d'un fichier du projet.
///
/// Dans un dépôt reçu d'un tiers, un dossier peut être un lien vers un autre endroit du disque :
/// y écrire sortirait du projet.
///
/// # Errors
///
/// Renvoie une erreur si le chemin sort du projet ou traverse un lien symbolique.
pub fn resolve(root: &Path, path: &Path) -> Result<PathBuf, CodegenError> {
    let mut current = root.to_owned();
    for part in safe(path)?.components() {
        current.push(part);
        if current.is_symlink() {
            return Err(CodegenError::UnsafePath(path.to_owned()));
        }
    }
    Ok(current)
}

pub(crate) fn read(root: &Path, path: &Path) -> Result<Option<Vec<u8>>, CodegenError> {
    match fs::read(resolve(root, path)?) {
        Ok(content) => Ok(Some(content)),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(source) => Err(CodegenError::Io {
            path: path.to_owned(),
            source,
        }),
    }
}

/// Remplace le fichier en une seule opération, jamais à moitié.
pub(crate) fn write(root: &Path, path: &Path, content: &[u8]) -> Result<(), CodegenError> {
    let target = resolve(root, path)?;
    let directory = target.parent().unwrap_or(root);
    let attempt = || {
        fs::create_dir_all(directory)?;
        let mut file = tempfile::Builder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            file.permissions(fs::Permissions::from_mode(0o666));
        }
        let mut file = file.tempfile_in(directory)?;
        file.write_all(content)?;
        file.persist(&target).map_err(|error| error.error)?;
        Ok(())
    };
    attempt().map_err(|source| CodegenError::Io {
        path: path.to_owned(),
        source,
    })
}

/// Supprime un fichier, puis ses dossiers devenus vides.
///
/// Un dossier vide dans `generated` serait pris par Cargo pour une crate.
pub(crate) fn remove(root: &Path, path: &Path) -> Result<(), CodegenError> {
    match fs::remove_file(resolve(root, path)?) {
        Err(source) if source.kind() != ErrorKind::NotFound => {
            return Err(CodegenError::Io {
                path: path.to_owned(),
                source,
            });
        }
        _ => {}
    }
    let parents = path.ancestors().skip(1);
    for parent in parents.take_while(|parent| !parent.as_os_str().is_empty()) {
        // Échoue sans effet dès qu'un dossier contient encore quelque chose.
        if fs::remove_dir(root.join(parent)).is_err() {
            break;
        }
    }
    Ok(())
}
