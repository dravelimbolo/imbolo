//! Écrans d'un client séparé, réunis pour son menu et sa navigation.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use fw_manifest::Manifest;

use crate::CodegenError;
use crate::module::{self, Input};
use crate::topology::IDENTITY_MODULE;
use crate::wiring::HEADER;

const PAGES: &str = "client/src/pages";

/// Liste les écrans présents : un écran supprimé disparaît du menu.
pub(crate) fn generate(
    root: &Path,
    manifest: &Manifest,
    files: &mut BTreeMap<PathBuf, String>,
) -> Result<(), CodegenError> {
    let mut imports = String::new();
    let mut names = Vec::new();
    for (module, resource) in screens(root)? {
        let name = format!("{module}_{resource}");
        let _ = writeln!(
            imports,
            "import {name} from \"../pages/{module}/{resource}/routes\";"
        );
        names.push(name);
    }
    let accounts = root.join(PAGES).join("auth/routes.ts").is_file();
    if accounts {
        imports.insert_str(0, "import auth from \"../pages/auth/routes\";\n");
    }
    let list = names.join(", ");
    let accounts = if accounts { "auth" } else { "[]" };
    let screens = format!(
        "// {HEADER}\nimport type {{ Screen }} from \"../app/screen\";\n{imports}\n/** Écrans de compte, vides si le projet n'a pas de comptes. */\nexport const accounts: Screen[\"routes\"] = {accounts};\n\nexport const screens: Screen[] = [{list}];\n"
    );
    files.insert("client/src/generated/screens.ts".into(), screens);
    let settings = format!(
        "// {HEADER}\n\n/** Vrai si l'inscription et l'oubli du mot de passe passent par un message. */\nexport const sendsMessages: boolean = {};\n",
        sends_messages(root, manifest)?
    );
    files.insert("client/src/generated/settings.ts".into(), settings);
    Ok(())
}

fn sends_messages(root: &Path, manifest: &Manifest) -> Result<bool, CodegenError> {
    if !manifest.modules().contains_key(IDENTITY_MODULE) {
        return Ok(false);
    }
    Ok(module::inputs(root, IDENTITY_MODULE)?.contains(&Input::Mailer))
}

/// Dossiers `<module>/<ressource>` contenant un fichier `routes.ts`, triés.
fn screens(root: &Path) -> Result<Vec<(String, String)>, CodegenError> {
    let mut found = Vec::new();
    for module in directories(&root.join(PAGES))? {
        for resource in directories(&root.join(PAGES).join(&module))? {
            let directory = root.join(PAGES).join(&module).join(&resource);
            if directory.join("routes.ts").is_file() {
                found.push((module.clone(), resource));
            }
        }
    }
    found.sort_unstable();
    Ok(found)
}

/// Un dossier dont le nom ne convient pas à TypeScript n'est pas un écran de `fw`.
fn directories(path: &Path) -> Result<Vec<String>, CodegenError> {
    let failed = |source| CodegenError::Io {
        path: path.to_owned(),
        source,
    };
    if !path.is_dir() {
        return Ok(Vec::new());
    }
    let mut names = Vec::new();
    for entry in fs::read_dir(path).map_err(failed)? {
        let entry = entry.map_err(failed)?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let is_simple = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_';
        if entry.path().is_dir() && name.chars().all(is_simple) {
            names.push(name);
        }
    }
    Ok(names)
}

/// Étape de l'image qui construit le client. L'image finale n'a pas Node.
pub(crate) fn docker_stage(directory: &str) -> String {
    format!(
        "FROM node:{NODE}-trixie-slim AS client\nWORKDIR {directory}/client\nCOPY client/package.json client/package-lock.json ./\nRUN --mount=type=cache,target=/root/.npm npm ci --no-fund --no-audit\nCOPY interface/styles ../interface/styles\nCOPY client ./\nRUN npm run build\n\n"
    )
}

/// Version de Node en maintenance longue, employée dans l'image.
const NODE: &str = "24";
pub(crate) const DOCKER_COPY: &str = "COPY --from=client {{directory}}/client/dist /usr/local/share/fw/client\nENV FW_CLIENT_DIR=/usr/local/share/fw/client\n";
