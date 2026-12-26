//! Écrans d'un client séparé, réunis pour son menu et sa navigation.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use imbolo_manifest::Manifest;

use crate::module::{self, Input};
use crate::project::Project;
use crate::topology::IDENTITY_MODULE;
use crate::wiring::HEADER;
use crate::{CodegenError, administration, translations};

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
        "// {HEADER}\n\n/** Vrai si le projet a des comptes. */\nexport const hasAccounts: boolean = {};\n\n/** Vrai si l'inscription et l'oubli du mot de passe passent par un message. */\nexport const sendsMessages: boolean = {};\n\n/** Vrai si le serveur a un espace d'administration. */\nexport const hasAdministration: boolean = {};\n",
        manifest.modules().contains_key(IDENTITY_MODULE),
        sends_messages(root, manifest)?,
        administration::is_installed(root)
    );
    files.insert("client/src/generated/settings.ts".into(), settings);
    files.insert("client/src/generated/icons.ts".into(), icons());
    let project = Project::read(root, manifest)?.typescript();
    files.insert("client/src/generated/project.ts".into(), project);
    let translations = translations(root, manifest)?;
    files.insert("client/src/generated/translations.ts".into(), translations);
    Ok(())
}

/// Mots connus et leur dessin, les mêmes que côté serveur.
fn icons() -> String {
    let mut text = format!(
        "// {HEADER}\n\n/** Dessin de Lucide, puis les noms qu'il illustre. */\nexport const icons: readonly (readonly [string, readonly string[]])[] = [\n"
    );
    for (icon, names) in imbolo_icons::KNOWN {
        let _ = writeln!(text, "  [{icon:?}, {names:?}],");
    }
    text + "];\n"
}

/// Textes de chaque langue, sauf la première : c'est celle du code.
fn translations(root: &Path, manifest: &Manifest) -> Result<String, CodegenError> {
    let mut text = format!(
        "// {HEADER}\n\n/** Langues du projet, celle par défaut en premier. */\nexport const languages: string[] = {:?};\n\n/** Textes traduits, classés par langue. */\nexport const translations: Record<string, Record<string, string>> = {{\n",
        manifest.languages()
    );
    for code in manifest.languages().iter().skip(1) {
        let _ = writeln!(text, "  {code:?}: {{");
        for (key, value) in translations::merged(root, manifest, code)? {
            let _ = writeln!(text, "    {}: {},", quoted(&key), quoted(&value));
        }
        text += "  },\n";
    }
    Ok(text + "};\n")
}

/// Texte TypeScript. Les échappements de Rust ne conviennent pas tous.
fn quoted(text: &str) -> String {
    let mut quoted = String::from("\"");
    for character in text.chars() {
        match character {
            '"' | '\\' => quoted.extend(['\\', character]),
            _ if character.is_control() => {
                let _ = write!(quoted, "\\u{:04x}", u32::from(character));
            }
            _ => quoted.push(character),
        }
    }
    quoted + "\""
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
