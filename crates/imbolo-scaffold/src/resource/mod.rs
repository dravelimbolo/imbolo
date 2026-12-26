//! Ajout d'une ressource complète à un module.
//!
//! Les fichiers créés appartiennent au développeur : ils ne sont jamais réécrits.

mod attributes;
mod client;
pub(crate) mod demo;
mod details;
mod documents;
mod existing;
mod field;
mod files;
mod inputs;
mod journal;
mod labels;
mod layout;
mod links;
mod pages;
mod render;
mod rules;
mod sample;
mod search;
mod target;
mod unique;
mod values;

use std::path::{Path, PathBuf};

use imbolo_manifest::{Database, Manifest};

pub use details::{Details, TextFormat};
pub use field::{Field, FieldType};
pub use files::{Attachment, Part};
pub use labels::{Label, Labels};
pub(crate) use layout::{Shape, shape};
pub use target::Target;

use crate::ScaffoldError;
use crate::workspace::{Workspace, reversible};
use render::render;

const RESERVED_FILE_NAMES: [&str; 17] = [
    "check_links",
    "complete",
    "content",
    "count",
    "create",
    "database",
    "delete",
    "fiche",
    "find",
    "insert",
    "links",
    "list",
    "new",
    "row",
    "rows",
    "suppression",
    "update",
];

/// Ressource à créer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resource {
    /// Nom au singulier, par exemple `Produit`.
    pub name: String,
    /// Nom employé dans les URL et la table.
    pub plural: String,
    /// Module qui la reçoit, créé s'il n'existe pas.
    pub module: String,
    /// Base du module. Celle d'un module déjà créé reste la sienne.
    pub database: Database,
    /// Ouvre toutes les URL, même en écriture, à des personnes non connectées.
    pub is_public: bool,
    /// Champs, sans l'identifiant ni les fichiers.
    pub fields: Vec<Field>,
    /// Fichiers joints.
    pub files: Vec<Attachment>,
    /// Libellés choisis pour la ressource elle-même.
    pub labels: Labels,
}

impl Resource {
    /// Début du nom des droits, comme `catalogue.produits`.
    #[must_use]
    pub fn scope(&self) -> String {
        format!("{}.{}", self.module, self.plural)
    }

    /// Nom des fichiers : `LigneCommande` devient `ligne_commande`.
    #[must_use]
    pub fn snake_name(&self) -> String {
        snake(&self.name)
    }

    fn validate(&self) -> Result<(), ScaffoldError> {
        let refuse = |message: String| Err(ScaffoldError::InvalidResource(message));
        let letters = self.name.chars().all(|c| c.is_ascii_alphanumeric());
        let snake_name = self.snake_name();
        if !self.name.starts_with(|c: char| c.is_ascii_uppercase()) || !letters {
            return refuse(format!(
                "« {} » : écrire le nom comme Produit ou LigneCommande",
                self.name
            ));
        }
        for name in [&snake_name, &self.plural, &self.module] {
            let is_reserved = matches!(
                name.as_str(),
                "mod" | "wiring" | "migrate" | "app" | "interface" | "pages"
            );
            if !is_identifier(name) || is_reserved || name.ends_with("_pages") {
                return refuse(format!("nom « {name} » invalide ou réservé"));
            }
        }
        if self.fields.is_empty() {
            return refuse("indiquer au moins un champ, par exemple nom:text".to_owned());
        }
        if self.fields.iter().all(Field::is_many) {
            return refuse(
                "une liste de liens accompagne un autre champ, par exemple nom:text".to_owned(),
            );
        }
        for (index, field) in self.fields.iter().enumerate() {
            if self.fields[..index]
                .iter()
                .any(|other| other.name == field.name)
            {
                return refuse(format!("le champ « {} » est répété", field.name));
            }
            // Un lien ajoute aussi à la réponse le nom de l'élément lié.
            let is_taken = |other: &Field| other.name == field.base();
            if field.target.is_some() && self.fields.iter().any(is_taken) {
                return refuse(format!(
                    "le champ « {} » porte déjà le nom du lien {}",
                    field.base(),
                    field.name
                ));
            }
        }
        for field in self.fields.iter().filter(|field| field.is_many()) {
            self.validate_table(&links::join_table(self, field))?;
        }
        self.validate_files()?;
        documents::validate(self)
    }

    fn validate_table(&self, table: &str) -> Result<(), ScaffoldError> {
        if table.len() <= files::MAXIMUM_TABLE_NAME {
            return Ok(());
        }
        Err(ScaffoldError::InvalidResource(format!(
            "le nom de table « {table} » est trop long : raccourcir le champ ou la ressource"
        )))
    }

    fn validate_files(&self) -> Result<(), ScaffoldError> {
        let refuse = |message: String| Err(ScaffoldError::InvalidResource(message));
        for (index, file) in self.files.iter().enumerate() {
            let name = &file.name;
            let is_field = |field: &Field| field.name == *name || field.base() == name;
            if self.files[..index].contains(file) || self.fields.iter().any(is_field) {
                return refuse(format!("le champ « {name} » est répété"));
            }
            // Ces mots sont déjà des adresses, des valeurs ou des méthodes du code produit.
            if RESERVED_FILE_NAMES.contains(&name.as_str()) {
                return refuse(format!("nom de fichier « {name} » réservé"));
            }
            self.validate_table(&files::table(self, file))?;
        }
        Ok(())
    }
}

/// Convertit un nom composé en minuscules séparées par `_`.
#[must_use]
pub fn snake(name: &str) -> String {
    let mut text = String::new();
    for (index, letter) in name.char_indices() {
        if letter.is_ascii_uppercase() && index > 0 {
            text.push('_');
        }
        text.push(letter.to_ascii_lowercase());
    }
    text
}

/// Vérifie qu'un nom peut servir dans Rust, une URL et une table.
fn is_identifier(name: &str) -> bool {
    let allowed = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_';
    name.starts_with(|c: char| c.is_ascii_lowercase())
        && name.len() <= 40
        && name.chars().all(allowed)
        && syn::parse_str::<syn::Ident>(name).is_ok()
}

/// Crée la ressource et met le câblage à jour. Rend les fichiers écrits ou complétés.
///
/// # Errors
///
/// En cas d'échec, le projet retrouve son état initial.
pub fn add(
    root: &Path,
    manifest: &Manifest,
    resource: &Resource,
    date: &str,
) -> Result<Vec<PathBuf>, ScaffoldError> {
    let mut resource = resource.clone();
    // Un module déjà créé garde sa base.
    if let Some(module) = manifest.modules().get(&resource.module) {
        resource.database = module.database.unwrap_or(resource.database);
    }
    resource.validate()?;
    if !resource.is_public
        && !manifest
            .modules()
            .contains_key(imbolo_codegen::IDENTITY_MODULE)
    {
        return Err(ScaffoldError::InvalidResource(
            "les URL seront réservées aux personnes connectées : lancer d'abord fw add auth, ou ajouter --public pour les ouvrir à tous".to_owned(),
        ));
    }
    let resource = target::resolve(root, manifest, &resource)?;
    reversible(root, |workspace| {
        write(workspace, manifest, &resource, date)
    })
}

fn write(
    workspace: &mut Workspace<'_>,
    manifest: &Manifest,
    resource: &Resource,
    date: &str,
) -> Result<(), ScaffoldError> {
    let name = resource.snake_name();
    let module = Path::new("modules").join(&resource.module);
    let source = module.join("src");
    let style = manifest.architecture().code;
    let layout = style.layout();
    let syntax = pages::syntax(workspace, manifest, &resource.module)?;
    let fill = |template| pages::share(&render(template, resource, style, date), syntax);
    if !manifest.modules().contains_key(&resource.module) {
        workspace.create(&module.join("Cargo.toml"), &fill(render::CARGO))?;
        workspace.create(&source.join("lib.rs"), &fill(render::LIBRARY))?;
        workspace.add_dependency(&resource.module, &format!("modules/{}", resource.module))?;
        if syntax.is_some() {
            workspace.create(&module.join("askama.toml"), crate::auth::ASKAMA)?;
        }
    } else if manifest.modules()[&resource.module].resources.is_empty() {
        return Err(ScaffoldError::InvalidResource(format!(
            "le module « {} » a été écrit à la main : choisir un autre module",
            resource.module
        )));
    }
    let layers = [
        (layout.model, "Règles métier.", render::MODEL),
        (layout.service, "Cas d'usage.", render::SERVICE),
        (
            layout.storage,
            "Stockage.",
            render::storage(resource.database),
        ),
        (layout.http, "URL publiques.", render::HTTP),
    ];
    for (layer, title, template) in layers {
        let directory = source.join(layer);
        workspace.create(&directory.join(format!("{name}.rs")), &fill(template))?;
        workspace.declare(&directory.join("mod.rs"), &name, title)?;
        if let Some((parent, child)) = layer.split_once('/') {
            let parent = source.join(parent).join("mod.rs");
            workspace.declare(&parent, child, "Adaptateurs du module.")?;
        }
    }
    let test = format!("app/tests/{}_{}.rs", resource.module, resource.plural);
    workspace.create(Path::new(&test), &fill(render::TEST))?;
    if let Some(syntax) = syntax {
        pages::write(workspace, resource, layout, syntax, |template| {
            render(template, resource, style, date)
        })?;
    }
    if manifest.client().is_some() {
        let project = imbolo_codegen::application_name(workspace.root())?;
        crate::client::write_resource(workspace, manifest, resource, &project)?;
    }

    let mut manifest = manifest.clone();
    manifest.add_resource(&resource.module, &name, resource.database)?;
    workspace.save_manifest(&manifest)
}
