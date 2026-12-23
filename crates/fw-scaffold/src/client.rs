//! Client séparé : projet, comptes et outillage.

use std::path::{Path, PathBuf};

use fw_manifest::{InterfaceKind, Manifest, Theme};

use crate::resource::Resource;
use crate::workspace::{Workspace, reversible};
use crate::{ScaffoldError, interface};

type Files = &'static [(&'static str, &'static str)];

macro_rules! files {
    ($directory:literal: $($path:literal from $source:literal),* $(,)?) => {
        &[$((
            concat!("client/", $path),
            include_str!(concat!("../templates/client/", $directory, "/", $source)),
        )),*]
    };
}

/// Fichiers sans lien avec un framework, les mêmes pour tous les clients.
const COMMON: Files = files![
    "common":
    ".gitignore" from "gitignore.txt",
    ".prettierignore" from "prettierignore.txt",
    "openapi.json" from "openapi.json",
    "openapi-ts.config.ts" from "openapi-ts.config.ts",
    "src/api/call.ts" from "src/api/call.ts",
    "src/api/display.ts" from "src/api/display.ts",
    "src/api/form.ts" from "src/api/form.ts",
    "src/api/session.ts" from "src/api/session.ts",
    "src/app/app.test.ts" from "src/app/app.test.ts",
    "src/test/api.ts" from "src/test/api.ts",
];
const COMMON_ACCOUNTS: Files = files![
    "common":
    "src/api/accounts.ts" from "auth/accounts.ts",
    "src/pages/auth/auth.test.ts" from "auth/auth.test.ts",
];

const REACT: Files = files![
    "react":
    "package.json" from "package.json",
    "package-lock.json" from "package-lock.json",
    "tsconfig.json" from "tsconfig.json",
    "vite.config.ts" from "vite.config.ts",
    "eslint.config.js" from "eslint.config.js",
    "index.html" from "index.html",
    "src/main.tsx" from "src/main.tsx",
    "src/app/App.tsx" from "src/app/App.tsx",
    "src/app/Cadre.tsx" from "src/app/Cadre.tsx",
    "src/app/Menu.tsx" from "src/app/Menu.tsx",
    "src/app/Reserve.tsx" from "src/app/Reserve.tsx",
    "src/app/routes.tsx" from "src/app/routes.tsx",
    "src/app/screen.ts" from "src/app/screen.ts",
    "src/app/session.ts" from "src/app/session.ts",
    "src/pages/Accueil.tsx" from "src/pages/Accueil.tsx",
    "src/pages/Erreur.tsx" from "src/pages/Erreur.tsx",
    "src/pages/Introuvable.tsx" from "src/pages/Introuvable.tsx",
    "src/test/app.tsx" from "src/test/app.tsx",
    "src/test/setup.ts" from "src/test/setup.ts",
    "src/ui/index.ts" from "src/ui/index.ts",
    "src/ui/Alerte.tsx" from "src/ui/Alerte.tsx",
    "src/ui/Bouton.tsx" from "src/ui/Bouton.tsx",
    "src/ui/Carte.tsx" from "src/ui/Carte.tsx",
    "src/ui/Champ.tsx" from "src/ui/Champ.tsx",
    "src/ui/EtatVide.tsx" from "src/ui/EtatVide.tsx",
    "src/ui/Tableau.tsx" from "src/ui/Tableau.tsx",
];
const REACT_ACCOUNTS: Files = files![
    "react":
    "src/pages/auth/routes.ts" from "auth/routes.ts",
    "src/pages/auth/Connexion.tsx" from "auth/Connexion.tsx",
    "src/pages/auth/Inscription.tsx" from "auth/Inscription.tsx",
    "src/pages/auth/MessageEnvoye.tsx" from "auth/MessageEnvoye.tsx",
    "src/pages/auth/MotDePasseChoix.tsx" from "auth/MotDePasseChoix.tsx",
    "src/pages/auth/MotDePasseOublie.tsx" from "auth/MotDePasseOublie.tsx",
];
/// Écrans d'une ressource, placés dans son dossier.
const REACT_RESOURCE: Files = files![
    "react":
    "Champs.tsx" from "resource/Champs.tsx",
    "Formulaire.tsx" from "resource/Formulaire.tsx",
    "Liste.tsx" from "resource/Liste.tsx",
    "Suppression.tsx" from "resource/Suppression.tsx",
    "queries.ts" from "resource/queries.ts",
    "routes.ts" from "resource/routes.ts",
];
const COMMON_RESOURCE: Files = files![
    "common":
    "data.ts" from "resource/data.ts",
    "ecrans.test.ts" from "resource/test.ts",
];

/// Page du client qui reçoit le lien d'un message.
pub(crate) const PASSWORD_PAGE: &str = "/app/auth/mot-de-passe";
const OLD_PASSWORD_PAGE: &str = "password_page: \"/mot-de-passe\"";

/// Fichiers propres à un framework.
struct Kit {
    project: Files,
    accounts: Files,
    resource: Files,
}

/// Rend `None` pour des écrans rendus par le serveur.
fn kit(kind: InterfaceKind) -> Option<Kit> {
    match kind {
        InterfaceKind::Server => None,
        InterfaceKind::React => Some(Kit {
            project: REACT,
            accounts: REACT_ACCOUNTS,
            resource: REACT_RESOURCE,
        }),
    }
}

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
    let name = fw_codegen::application_name(root)?;
    let mut changed = manifest.clone();
    changed.add_interface(kind, Theme::default())?;
    let mut unread = Vec::new();
    let files = reversible(root, |workspace| {
        write(workspace, &changed, kind, &name)?;
        if changed.modules().contains_key(fw_codegen::IDENTITY_MODULE) {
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

/// Écrit le projet du client, sans ses écrans.
pub(crate) fn write(
    workspace: &mut Workspace<'_>,
    manifest: &Manifest,
    kind: InterfaceKind,
    name: &str,
) -> Result<(), ScaffoldError> {
    let Some(kit) = kit(kind) else {
        return Ok(());
    };
    for (path, content) in COMMON.iter().chain(kit.project) {
        workspace.create(Path::new(path), &content.replace("{{name}}", name))?;
    }
    if manifest.has_interface(InterfaceKind::Server) {
        return Ok(());
    }
    interface::write_styles(workspace)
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

/// Écrit les écrans d'une ressource si le projet a un client.
pub(crate) fn write_resource(
    workspace: &mut Workspace<'_>,
    manifest: &Manifest,
    resource: &Resource,
    name: &str,
) -> Result<(), ScaffoldError> {
    let Some(kit) = manifest.client().and_then(kit) else {
        return Ok(());
    };
    let directory = Path::new("client/src/pages").join(&resource.module);
    let directory = directory.join(&resource.plural);
    for (path, content) in COMMON_RESOURCE.iter().chain(kit.resource) {
        let file = path.trim_start_matches("client/");
        let content = resource.fill_client(content).replace("{{project}}", name);
        workspace.create(&directory.join(file), &content)?;
    }
    Ok(())
}
