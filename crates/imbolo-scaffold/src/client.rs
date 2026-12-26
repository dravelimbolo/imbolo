//! Client séparé : projet, comptes et outillage.

mod kits;

use std::path::{Path, PathBuf};

use imbolo_manifest::{InterfaceKind, Manifest, Theme};

use self::kits::{COMMON, COMMON_ACCOUNTS, COMMON_FILES, COMMON_RESOURCE, kit};
use crate::resource::{Resource, shape};
use crate::theme::{self, Contents};
use crate::workspace::{Workspace, reversible};
use crate::{ScaffoldError, interface};

/// Page du client qui reçoit le lien d'un message.
pub(crate) const PASSWORD_PAGE: &str = "/app/auth/mot-de-passe";
const OLD_PASSWORD_PAGE: &str = "password_page: \"/mot-de-passe\"";

/// Ajoute un client à un projet, avec les écrans des comptes et des ressources déjà présents.
///
/// Rend les fichiers écrits, et les ressources dont les champs n'ont pas pu être relus.
///
/// # Errors
///
/// En cas d'échec, le projet retrouve son état initial.
pub fn add(
    root: &Path,
    manifest: &Manifest,
    kind: InterfaceKind,
) -> Result<(Vec<PathBuf>, Vec<String>), ScaffoldError> {
    let name = imbolo_codegen::application_name(root)?;
    let mut changed = manifest.clone();
    // Un thème déjà choisi est gardé.
    changed.add_interface(kind, Theme::default())?;
    let mut unread = Vec::new();
    let files = reversible(root, |workspace| {
        write(workspace, &changed, kind, &name)?;
        if changed
            .modules()
            .contains_key(imbolo_codegen::IDENTITY_MODULE)
        {
            write_accounts(workspace, &changed, &name)?;
            use_password_page(workspace, &changed)?;
        }
        for (module, content) in changed.modules() {
            for resource in &content.resources {
                match Resource::read(root, &changed, module, resource)? {
                    Some(resource) => write_resource(workspace, &changed, &resource, &name)?,
                    None => unread.push(format!("{module}/{resource}")),
                }
            }
        }
        workspace.save_manifest(&changed)
    })?;
    Ok((files, unread))
}

/// Fichiers du projet d'un client, sans ses écrans.
pub(crate) fn project_files(kind: InterfaceKind) -> Contents {
    let kit = kit(kind).map_or(&[][..], |kit| kit.project);
    let drawings = [
        ("client/src/ui/icones.svg", imbolo_icons::ICONS),
        ("client/src/ui/LICENCE-LUCIDE.txt", imbolo_icons::LICENCE),
    ];
    let files = COMMON.iter().chain(kit).copied();
    files.chain(drawings).collect()
}

/// Écrit le projet du client, sans ses écrans.
pub(crate) fn write(
    workspace: &mut Workspace<'_>,
    manifest: &Manifest,
    kind: InterfaceKind,
    name: &str,
) -> Result<(), ScaffoldError> {
    let theme = manifest
        .interface()
        .map_or_else(Theme::default, |found| found.theme);
    for (path, content) in theme::interface_files(kind, theme) {
        workspace.create(Path::new(path), &content.replace("{{name}}", name))?;
    }
    if manifest.has_interface(InterfaceKind::Server) {
        return interface::write_welcome(workspace);
    }
    let theme = manifest
        .interface()
        .map_or_else(Theme::default, |found| found.theme);
    interface::write_styles(workspace, theme)
}

/// Écrit les écrans de compte si le projet a un client.
pub(crate) fn write_accounts(
    workspace: &mut Workspace<'_>,
    manifest: &Manifest,
    name: &str,
) -> Result<(), ScaffoldError> {
    let Some(kit) = manifest.client().and_then(kit) else {
        return Ok(());
    };
    for (path, content) in COMMON_ACCOUNTS.iter().chain(kit.accounts) {
        workspace.create(Path::new(path), &content.replace("{{name}}", name))?;
    }
    Ok(())
}

/// Un réglage déjà changé par le développeur est gardé.
fn use_password_page(
    workspace: &mut Workspace<'_>,
    manifest: &Manifest,
) -> Result<(), ScaffoldError> {
    let module = Path::new("modules/auth/src/lib.rs");
    let is_original = workspace.read(module)?.contains(OLD_PASSWORD_PAGE);
    if manifest.has_interface(InterfaceKind::Server) || !is_original {
        return Ok(());
    }
    let new = format!("password_page: \"{PASSWORD_PAGE}\"");
    workspace.replace(module, OLD_PASSWORD_PAGE, &new)
}

/// Écrans d'une ressource, si le projet a un client.
pub(crate) fn resource_files(
    manifest: &Manifest,
    resource: &Resource,
) -> Vec<(PathBuf, &'static str)> {
    let Some(kit) = manifest.client().and_then(kit) else {
        return Vec::new();
    };
    let directory = Path::new("client/src/pages").join(&resource.module);
    let directory = directory.join(&resource.plural);
    let attached = COMMON_FILES.iter().chain(kit.files);
    let attached = attached.filter(|_| !resource.files.is_empty());
    let elements = (kit.elements)(shape(resource));
    let files = COMMON_RESOURCE.iter().chain(kit.resource).chain(elements);
    let files = files.chain(attached);
    files
        .map(|(path, content)| {
            let file = path.trim_start_matches("client/");
            (directory.join(file), *content)
        })
        .collect()
}

/// Écrit les écrans d'une ressource si le projet a un client.
pub(crate) fn write_resource(
    workspace: &mut Workspace<'_>,
    manifest: &Manifest,
    resource: &Resource,
    name: &str,
) -> Result<(), ScaffoldError> {
    for (path, content) in resource_files(manifest, resource) {
        let content = resource.fill_client(content).replace("{{project}}", name);
        workspace.create(&path, &content)?;
    }
    Ok(())
}
