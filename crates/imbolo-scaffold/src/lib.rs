//! Création d'un projet complet, écrit en une seule opération.

pub mod admin;
pub mod auth;
pub mod client;
pub mod dashboard;
pub mod demo;
mod interface;
pub mod mail;
mod name;
pub mod resource;
pub mod shared;
pub mod theme;
pub mod websocket;
mod workspace;

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use imbolo_codegen::{Changes, CodegenError};
use imbolo_manifest::{
    CodeStyle, Database, Deployment, FILE_NAME, InterfaceKind, Manifest, ManifestError,
    TemplateSyntax, Theme,
};

pub use name::validate as validate_name;

/// Premières commandes d'un projet qui a des comptes.
const START: &str = "fw migrate\nfw superuser\n";

/// Origine des crates du framework dans le projet créé.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RuntimeSource {
    /// Dossier local contenant les crates du framework.
    Path(PathBuf),
    /// Version publiée sur crates.io.
    Published(String),
}

/// Choix du développeur.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Options {
    /// Nom du projet et de son exécutable.
    pub name: String,
    /// Organisation du code.
    pub code: CodeStyle,
    /// Déploiement du projet.
    pub deployment: Deployment,
    /// Base proposée aux nouveaux modules.
    pub database: Database,
    /// Écrans du projet, ou `None` pour ne fournir que des API.
    pub interface: Option<InterfaceKind>,
    /// Comptes et espace d'administration, si le projet a des pages.
    pub has_accounts: bool,
    /// Apparence des écrans.
    pub theme: Theme,
    /// Syntaxe des pages du serveur.
    pub syntax: TemplateSyntax,
    /// Origine du runtime.
    pub runtime: RuntimeSource,
}

impl Options {
    /// Indique si le projet naît avec son espace d'administration, qui est fait de pages.
    #[must_use]
    pub fn administered(&self) -> bool {
        self.has_accounts && self.interface == Some(InterfaceKind::Server)
    }
}

/// Raison pour laquelle le projet n'a pas été créé.
#[derive(Debug, thiserror::Error)]
pub enum ScaffoldError {
    /// Nom inutilisable.
    #[error("nom de projet « {0} » invalide : {1}")]
    InvalidName(String, &'static str),
    /// Destination déjà occupée.
    #[error("{} existe déjà et n'est pas un dossier vide, rien n'a été écrit", .0.display())]
    Occupied(PathBuf),
    /// Ressource impossible à créer telle quelle.
    #[error("{0}")]
    InvalidResource(String),
    /// Fichier trop différent de celui fourni pour être complété.
    #[error("{} a été personnalisé, rien n'a été modifié : y écrire `{line}`, puis recommencer", path.display())]
    Customized {
        /// Fichier laissé intact.
        path: PathBuf,
        /// Texte attendu.
        line: String,
    },
    /// Le projet n'a pas de comptes.
    #[error("les notifications sont liées à un compte : lancer d'abord fw add auth")]
    MissingAccounts,
    /// Le projet ne fournit que des API.
    #[error("le tableau de bord est une page : il demande un projet créé avec --interface serveur")]
    MissingInterface,
    /// L'espace d'administration est fait de pages.
    #[error(
        "l'espace d'administration est fait de pages : il demande un projet créé avec --interface serveur"
    )]
    MissingPages,
    /// Personne ne pourrait ouvrir l'espace d'administration.
    #[error("l'espace d'administration demande des comptes : lancer d'abord fw add auth")]
    MissingAdministrator,
    /// Aucun écran à présenter autrement.
    #[error("ce projet n'a pas d'écrans : lancer d'abord fw add react, vue ou angular")]
    MissingScreens,
    /// Fichiers du thème modifiés par le développeur.
    #[error("rien n'a été modifié, car ces fichiers ont été personnalisés : {}", list(.0))]
    CustomizedTheme(Vec<PathBuf>),
    /// Fichier du développeur déjà présent.
    #[error("{} existe déjà, rien n'a été modifié", .0.display())]
    FileExists(PathBuf),
    /// Module extérieur qui ne convient pas, ou dont l'installation a échoué.
    #[error("rien n'a été installé : {0}")]
    RefusedModule(String),
    /// Modèle de manifeste refusé.
    #[error(transparent)]
    Manifest(#[from] ManifestError),
    /// Génération du câblage impossible.
    #[error(transparent)]
    Codegen(#[from] CodegenError),
    /// Erreur du système de fichiers.
    #[error("{} : {source}", path.display())]
    Io {
        /// Élément concerné.
        path: PathBuf,
        /// Cause système.
        source: io::Error,
    },
}

fn list(paths: &[PathBuf]) -> String {
    let names: Vec<_> = paths
        .iter()
        .map(|path| path.display().to_string())
        .collect();
    names.join(", ")
}

/// Crée le projet dans `destination`, absente ou vide.
///
/// # Errors
///
/// En cas d'échec, la destination reste dans son état initial.
pub fn create(destination: &Path, options: &Options) -> Result<(), ScaffoldError> {
    let failed = |source| ScaffoldError::Io {
        path: destination.to_owned(),
        source,
    };
    validate_name(&options.name)
        .map_err(|reason| ScaffoldError::InvalidName(options.name.clone(), reason))?;
    ensure_free(destination)?;
    let parent = match destination.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent,
        _ => Path::new("."),
    };
    fs::create_dir_all(parent).map_err(failed)?;
    // Le dossier préparé à côté n'apparaît sous son nom qu'une fois complet.
    let draft = tempfile::Builder::new()
        .prefix(".fw-new-")
        .tempdir_in(parent)
        .map_err(failed)?;
    let project = draft.path().join("project");
    write_files(&project, options)?;
    if options.administered() {
        add_accounts(&project, options.database)?;
    }
    if destination.exists() {
        fs::remove_dir(destination).map_err(failed)?;
    }
    fs::rename(&project, destination).map_err(failed)
}

/// Ajoute les comptes et l'administration, comme `fw add auth` puis `fw add admin`.
fn add_accounts(root: &Path, database: Database) -> Result<(), ScaffoldError> {
    let manifest = || {
        let path = root.join(FILE_NAME);
        let text = fs::read_to_string(&path);
        let text = text.map_err(|source| ScaffoldError::Io { path, source })?;
        Manifest::parse(&text).map_err(ScaffoldError::from)
    };
    auth::add(root, &manifest()?, database)?;
    admin::add(root, &manifest()?)?;
    Ok(())
}

fn ensure_free(destination: &Path) -> Result<(), ScaffoldError> {
    let occupied = match fs::read_dir(destination) {
        Ok(mut entries) => entries.next().is_some(),
        Err(error) => error.kind() != io::ErrorKind::NotFound,
    };
    if occupied {
        return Err(ScaffoldError::Occupied(destination.to_owned()));
    }
    Ok(())
}

fn write_files(root: &Path, options: &Options) -> Result<(), ScaffoldError> {
    let render = |template: &str| {
        template
            .replace("{{name}}", &options.name)
            .replace("{{code}}", options.code.as_str())
            .replace("{{deployment}}", options.deployment.as_str())
            .replace("{{database}}", options.database.as_str())
            .replace("{{runtime}}", &source(&options.runtime, "imbolo-runtime"))
            .replace("{{data}}", &source(&options.runtime, "imbolo-data"))
            .replace("{{start}}", if options.administered() { START } else { "" })
    };
    let manifest = render(include_str!("../templates/fw.toml.txt"));
    let files = [
        (FILE_NAME, manifest.clone()),
        (
            "Cargo.toml",
            render(include_str!("../templates/Cargo.toml.txt")),
        ),
        (
            "deny.toml",
            render(include_str!("../templates/deny.toml.txt")),
        ),
        (
            "README.md",
            render(include_str!("../templates/README.md.txt")),
        ),
        (
            ".gitignore",
            render(include_str!("../templates/gitignore.txt")),
        ),
        (
            "app/Cargo.toml",
            render(include_str!("../templates/app.Cargo.toml.txt")),
        ),
        (
            "app/src/main.rs",
            render(include_str!("../templates/main.rs.txt")),
        ),
        (
            "app/tests/http.rs",
            render(include_str!("../templates/http.rs.txt")),
        ),
        (
            "app/tests/support/mod.rs",
            render(include_str!("../templates/support.rs.txt")),
        ),
        // Cargo refuse un motif de workspace dont le dossier n'existe pas.
        ("contracts/.gitkeep", String::new()),
        ("modules/.gitkeep", String::new()),
    ];
    for (path, content) in files {
        write(&root.join(path), &content)?;
    }
    let mut manifest = Manifest::parse(&manifest)?;
    if let Some(kind) = options.interface {
        interface::add(root, &mut manifest, kind, options)?;
    }
    let wiring = imbolo_codegen::generate(root, &manifest)?;
    Changes::compute(root, wiring)?.apply(root)?;
    Ok(())
}

fn write(path: &Path, content: &str) -> Result<(), ScaffoldError> {
    let directory = path.parent().unwrap_or(path);
    fs::create_dir_all(directory)
        .and_then(|()| fs::write(path, content))
        .map_err(|source| ScaffoldError::Io {
            path: path.to_owned(),
            source,
        })
}

fn source(source: &RuntimeSource, package: &str) -> String {
    // La forme de débogage échappe les guillemets et les barres inverses, comme TOML.
    match source {
        RuntimeSource::Path(path) => format!("path = {:?}", path.join(package).to_string_lossy()),
        RuntimeSource::Published(version) => format!("version = {version:?}"),
    }
}
