//! Module pris dans un autre projet `fw`.
//!
//! Il est lu en entier avant d'être montré : ce qui est installé est ce qui a été montré.

mod crates;
mod files;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use imbolo_codegen::Ledger;
use imbolo_manifest::{CodeStyle, Deployment, FILE_NAME, InterfaceKind, Manifest, Module};

use self::crates::Crates;
use crate::resource::Resource;
use crate::workspace::{Workspace, reversible};
use crate::{ScaffoldError, client};

/// Modules fournis par `fw add`, présents dans un projet sans être ceux de l'équipe.
const PROVIDED: [&str; 2] = [imbolo_codegen::IDENTITY_MODULE, "notifications"];

/// Module prêt à être montré, puis installé.
#[derive(Debug)]
pub struct SharedModule {
    name: String,
    content: Module,
    code: CodeStyle,
    has_accounts: bool,
    files: BTreeMap<PathBuf, String>,
    crates: Crates,
    resources: Vec<Resource>,
}

fn refused(message: impl Into<String>) -> ScaffoldError {
    ScaffoldError::RefusedModule(message.into())
}

fn choose(manifest: &Manifest, wanted: Option<&str>) -> Result<String, ScaffoldError> {
    let names = || manifest.modules().keys();
    if let Some(wanted) = wanted {
        let found = names().find(|name| *name == wanted);
        return found
            .cloned()
            .ok_or_else(|| refused(format!("le module « {wanted} » est absent de cette source")));
    }
    let own: Vec<_> = names()
        .filter(|name| !PROVIDED.contains(&name.as_str()))
        .cloned()
        .collect();
    match &own[..] {
        [name] => Ok(name.clone()),
        [] => Err(refused("cette source ne contient aucun module à partager")),
        _ => Err(refused(format!(
            "cette source contient plusieurs modules, en choisir un avec --module : {}",
            own.join(", ")
        ))),
    }
}

impl SharedModule {
    /// Lit un module dans un projet, sans exécuter aucun code.
    ///
    /// # Errors
    ///
    /// Renvoie une erreur si le projet est invalide, ou si le module contient un lien, un
    /// fichier binaire ou une dépendance prise ailleurs que sur le registre de Cargo.
    pub fn read(source: &Path, wanted: Option<&str>) -> Result<Self, ScaffoldError> {
        let manifest = Manifest::parse(&files::text(source, Path::new(FILE_NAME))?)?;
        let name = choose(&manifest, wanted)?;
        let mut files = files::collect(source, &name)?;
        // Un fichier généré est produit de nouveau par le projet qui reçoit le module.
        let ledger = Ledger::load(source)?;
        files.retain(|path, _| !ledger.contains(path));
        let workspace = files::text(source, Path::new("Cargo.toml"))?;
        let content = manifest.modules()[&name].clone();
        let others: Vec<_> = content
            .depends_on
            .iter()
            .chain(&content.listens_to)
            .collect();
        let crates = Crates::read(&name, &others, &files, &workspace)?;
        let code = manifest.architecture().code;
        let http = Path::new("modules")
            .join(&name)
            .join("src")
            .join(code.layout().http);
        let resources = content.resources.iter().filter_map(|resource| {
            let text = files.get(&http.join(format!("{resource}.rs")))?;
            Resource::parse(text, &name, content.database)
        });
        Ok(Self {
            resources: resources.collect(),
            content,
            code,
            has_accounts: manifest
                .modules()
                .contains_key(imbolo_codegen::IDENTITY_MODULE),
            name,
            files,
            crates,
        })
    }

    /// Nom du module.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Description du module dans son projet d'origine.
    #[must_use]
    pub fn content(&self) -> &Module {
        &self.content
    }

    /// Fichiers à écrire, avec leur texte.
    #[must_use]
    pub fn files(&self) -> &BTreeMap<PathBuf, String> {
        &self.files
    }

    /// Écrans créés dans le client du projet, s'il en a un.
    #[must_use]
    pub fn screens(&self, manifest: &Manifest) -> Vec<PathBuf> {
        let screens = self.resources.iter();
        let screens = screens.flat_map(|resource| client::resource_files(manifest, resource));
        screens.map(|(path, _)| path).collect()
    }

    /// Crates de `fw` dont le module a besoin.
    pub fn framework(&self) -> impl Iterator<Item = &str> {
        self.crates.framework()
    }

    /// Crates publiées dont le module a besoin, avec leur version.
    pub fn crates(&self) -> impl Iterator<Item = (&str, &str)> {
        self.crates.published()
    }

    /// Indique si le module a été écrit pour un projet avec des comptes, absents de celui-ci.
    #[must_use]
    pub fn lacks_accounts(&self, manifest: &Manifest) -> bool {
        self.has_accounts
            && !manifest
                .modules()
                .contains_key(imbolo_codegen::IDENTITY_MODULE)
    }

    /// Indique si Cargo exécute un programme du module pendant la compilation.
    #[must_use]
    pub fn has_build_script(&self) -> bool {
        self.crates.has_build_script
    }

    /// Prépare le manifeste du projet, sans rien écrire.
    ///
    /// # Errors
    ///
    /// Renvoie la première raison pour laquelle le module ne convient pas au projet.
    pub fn fit(&self, root: &Path, manifest: &Manifest) -> Result<Manifest, ScaffoldError> {
        let code = manifest.architecture().code;
        if self.code != code {
            return Err(refused(format!(
                "ce module est organisé en {}, et ce projet en {}",
                self.code.as_str(),
                code.as_str()
            )));
        }
        let needed = self.content.depends_on.iter();
        let needed = needed.chain(&self.content.listens_to);
        let missing = needed.filter(|name| !manifest.modules().contains_key(*name));
        let missing: Vec<_> = missing.map(String::as_str).collect();
        if !missing.is_empty() {
            return Err(refused(format!(
                "ce module a besoin de modules absents du projet : {}",
                missing.join(", ")
            )));
        }
        if self.has_pages() && !manifest.has_interface(InterfaceKind::Server) {
            return Err(refused(
                "ce module contient des pages : il demande un projet créé avec --interface serveur",
            ));
        }
        let contract = Path::new("modules")
            .join(&self.name)
            .join("src/contract.rs");
        let is_monolith = manifest.architecture().deployment == Deployment::Monolith;
        let has_inner_contract = self.files.contains_key(&contract);
        self.crates
            .check_layout(root, &self.name, has_inner_contract, is_monolith)?;
        let mut changed = manifest.clone();
        changed.import_module(&self.name, &self.content)?;
        let mut files = self.files.keys().cloned().chain(self.screens(&changed));
        match files.find(|path| root.join(path).exists()) {
            Some(path) => Err(ScaffoldError::FileExists(path)),
            None => Ok(changed),
        }
    }

    fn has_pages(&self) -> bool {
        let templates = Path::new("modules").join(&self.name).join("templates");
        self.crates.has_interface || self.files.keys().any(|path| path.starts_with(&templates))
    }

    /// Installe le module, puis lance `verify`. Rend les fichiers écrits ou complétés.
    ///
    /// # Errors
    ///
    /// En cas d'échec, y compris de `verify`, le projet retrouve son état initial.
    pub fn install(
        &self,
        root: &Path,
        manifest: &Manifest,
        verify: impl FnOnce(&Manifest) -> Result<(), String>,
    ) -> Result<Vec<PathBuf>, ScaffoldError> {
        let changed = self.fit(root, manifest)?;
        reversible(root, |workspace| {
            // La compilation le crée ou le complète.
            workspace.protect(Path::new("Cargo.lock"));
            for (path, content) in &self.files {
                workspace.overwrite(path, content)?;
            }
            self.crates.declare(workspace)?;
            self.write_screens(workspace, &changed)?;
            workspace.save_manifest(&changed)?;
            verify(&changed).map_err(ScaffoldError::RefusedModule)
        })
    }

    /// Un projet avec un client séparé reçoit aussi les écrans des ressources.
    fn write_screens(
        &self,
        workspace: &mut Workspace<'_>,
        manifest: &Manifest,
    ) -> Result<(), ScaffoldError> {
        if manifest.client().is_none() {
            return Ok(());
        }
        let project = imbolo_codegen::application_name(workspace.root())?;
        for resource in &self.resources {
            client::write_resource(workspace, manifest, resource, &project)?;
        }
        Ok(())
    }
}
