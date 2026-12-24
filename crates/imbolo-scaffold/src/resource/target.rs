//! Recherche de la ressource visée par un lien.

use std::path::Path;

use imbolo_manifest::Manifest;

use super::{Field, FieldType, Resource};
use crate::ScaffoldError;

/// Liens suivis avant de conclure que des ressources se visent en boucle.
const MAXIMUM_DEPTH: usize = 8;

/// Ressource visée par un lien.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    /// Nom au singulier, par exemple `Categorie`.
    pub name: String,
    /// Description, lue dans le projet avant de créer le lien.
    pub(super) resource: Option<Box<Resource>>,
}

impl Target {
    pub(super) fn named(name: &str) -> Self {
        Self {
            name: name.to_owned(),
            resource: None,
        }
    }

    /// Nom des fichiers de la ressource visée.
    pub(super) fn snake_name(&self) -> String {
        super::snake(&self.name)
    }

    /// Champ affiché à la place de l'identifiant : le premier texte obligatoire.
    pub(super) fn shown(&self) -> Option<&Field> {
        let mut fields = self.resource.as_ref()?.fields.iter();
        fields.find(|field| field.kind == FieldType::Text && !field.optional)
    }
}

/// Complète chaque lien avec la description de la ressource visée.
pub(super) fn resolve(
    root: &Path,
    manifest: &Manifest,
    resource: &Resource,
) -> Result<Resource, ScaffoldError> {
    let resolved = follow(root, manifest, resource, 0)?;
    let open_target = |field: &Field| {
        let target = field.target.as_ref()?;
        let is_protected = !target.resource.as_ref()?.is_public;
        (resource.is_public && is_protected).then(|| target.name.clone())
    };
    if let Some(name) = resolved.fields.iter().find_map(open_target) {
        return refuse(format!(
            "{name} est réservée aux personnes connectées : une ressource --public montrerait ses noms à tous"
        ));
    }
    Ok(resolved)
}

fn follow(
    root: &Path,
    manifest: &Manifest,
    resource: &Resource,
    depth: usize,
) -> Result<Resource, ScaffoldError> {
    if depth > MAXIMUM_DEPTH {
        return refuse(format!("les liens de {} forment une boucle", resource.name));
    }
    let mut resolved = resource.clone();
    for field in &mut resolved.fields {
        let Some(target) = &mut field.target else {
            continue;
        };
        if target.name == resource.name {
            return refuse(format!(
                "{} ne peut pas encore se viser elle-même",
                target.name
            ));
        }
        let found = read(root, manifest, &resource.module, target)?;
        target.resource = Some(Box::new(follow(root, manifest, &found, depth + 1)?));
    }
    Ok(resolved)
}

fn read(
    root: &Path,
    manifest: &Manifest,
    module: &str,
    target: &Target,
) -> Result<Resource, ScaffoldError> {
    let (name, file) = (&target.name, target.snake_name());
    let mut owners = manifest.modules().iter();
    let owner = |content: &imbolo_manifest::Module| content.resources.contains(&file);
    if manifest.modules().get(module).is_some_and(owner) {
        let found = Resource::read(root, manifest, module, &file)?;
        return found.map_or_else(
            || {
                refuse(format!(
                    "la requête de {name} a été réécrite à la main : créer ce lien à la main"
                ))
            },
            Ok,
        );
    }
    match owners.find(|(_, content)| owner(content)) {
        Some((other, _)) => refuse(format!(
            "{name} appartient au module « {other} » : un lien reste dans un module. Enregistrer son identifiant avec un champ int, et la lire par le contrat de « {other} »"
        )),
        None => refuse(format!(
            "la ressource {name} n'existe pas dans le module « {module} » : la créer d'abord"
        )),
    }
}

fn refuse<T>(message: String) -> Result<T, ScaffoldError> {
    Err(ScaffoldError::InvalidResource(message))
}
