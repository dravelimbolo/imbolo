//! Droits exigés par le code des modules, proposés par l'écran des groupes.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use imbolo_manifest::Manifest;
use syn::visit::{self, Visit};
use syn::{Expr, ExprCall, Item, Lit};

use crate::module::layer_file;
use crate::topology::IDENTITY_MODULE;
use crate::wiring::{Files, HEADER};
use crate::{CodegenError, contract};
use crate::{administration, navigation};

const PATH: &str = "modules/auth/src/permissions.rs";
/// La base garde un droit dans une colonne de cette longueur.
const MAXIMUM_LENGTH: usize = 190;

/// Écrit la liste, si le module `auth` la déclare.
pub(crate) fn generate(
    root: &Path,
    manifest: &Manifest,
    files: &mut Files,
) -> Result<(), CodegenError> {
    if !is_declared(root, manifest)? {
        return Ok(());
    }
    let mut scopes = String::new();
    for (scope, permissions) in used(root, manifest)? {
        let title = title(root, manifest, &scope)?;
        let _ = write!(
            scopes,
            "Scope {{ title: {title:?}, permissions: &{permissions:?} }},"
        );
    }
    let text = format!(
        "//! Droits exigés par les modules. {HEADER}\n\nuse imbolo_auth::Scope;\n\npub const ALL: &[Scope] = &[{scopes}];\n"
    );
    files.insert(PATH.into(), text);
    Ok(())
}

fn is_declared(root: &Path, manifest: &Manifest) -> Result<bool, CodegenError> {
    if !manifest.modules().contains_key(IDENTITY_MODULE) {
        return Ok(false);
    }
    let library = PathBuf::from(format!("modules/{IDENTITY_MODULE}/src/lib.rs"));
    let syntax = contract::parse(root, &library)?;
    let mut items = syntax.items.iter();
    Ok(items.any(
        |item| matches!(item, Item::Mod(module) if module.ident == "permissions" && module.content.is_none()),
    ))
}

/// Droits de chaque élément, dans l'ordre où le code les cite.
fn used(root: &Path, manifest: &Manifest) -> Result<BTreeMap<String, Vec<String>>, CodegenError> {
    let mut scopes = BTreeMap::<String, Vec<String>>::new();
    if administration::is_installed(root) {
        let permission = administration::PERMISSION.to_owned();
        scopes.extend(
            scope(administration::PERMISSION)
                .map(|scope| (scope.to_owned(), vec![permission.clone()])),
        );
    }
    for module in manifest.modules().keys() {
        let mut paths = Vec::new();
        sources(
            root,
            &PathBuf::from(format!("modules/{module}/src")),
            &mut paths,
        )?;
        paths.sort_unstable();
        for path in paths {
            let mut reader = Reader::default();
            reader.visit_file(&contract::parse(root, &path)?);
            for permission in reader.0 {
                let scope = scope(&permission).ok_or_else(|| CodegenError::Unsupported {
                    path: path.clone(),
                    message: format!("le droit {permission:?} doit s'écrire comme \"catalogue.produits.voir\", en minuscules et en {MAXIMUM_LENGTH} caractères au plus"),
                })?;
                let permissions = scopes.entry(scope.to_owned()).or_default();
                if !permissions.contains(&permission) {
                    permissions.push(permission);
                }
            }
        }
    }
    Ok(scopes)
}

/// Rend `catalogue.produits` pour `catalogue.produits.voir`.
///
/// Un droit devient une valeur de formulaire et une condition du menu : seuls ces caractères
/// sont acceptés.
pub(crate) fn scope(permission: &str) -> Option<&str> {
    let is_plain = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || "_-".contains(c);
    let mut parts = permission.split('.');
    let is_valid = permission.len() <= MAXIMUM_LENGTH
        && parts.all(|part| !part.is_empty() && part.chars().all(is_plain));
    let (scope, _) = permission.rsplit_once('.')?;
    is_valid.then_some(scope)
}

#[derive(Default)]
struct Reader(Vec<String>);

impl<'a> Visit<'a> for Reader {
    fn visit_expr_call(&mut self, call: &'a ExprCall) {
        let found = rule(call).filter(|(name, _)| name == "Permission");
        self.0.extend(found.map(|(_, text)| text));
        visit::visit_expr_call(self, call);
    }
}

/// Lit une règle qui porte un texte, comme `Access::Permission("…")` ou `Access::Role("…")`.
pub(crate) fn rule(call: &ExprCall) -> Option<(String, String)> {
    let Expr::Path(name) = &*call.func else {
        return None;
    };
    let mut names = name.path.segments.iter().rev();
    let (last, parent) = (names.next()?, names.next()?);
    if parent.ident != "Access" {
        return None;
    }
    match call.args.first()? {
        Expr::Lit(text) => match &text.lit {
            Lit::Str(text) => Some((last.ident.to_string(), text.value())),
            _ => None,
        },
        _ => None,
    }
}

fn sources(root: &Path, directory: &Path, found: &mut Vec<PathBuf>) -> Result<(), CodegenError> {
    let failed = |source| CodegenError::Io {
        path: directory.to_owned(),
        source,
    };
    for entry in fs::read_dir(root.join(directory)).map_err(failed)? {
        let path = directory.join(entry.map_err(failed)?.file_name());
        if root.join(&path).is_dir() {
            sources(root, &path, found)?;
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            found.push(path);
        }
    }
    Ok(())
}

/// Titre de la liste d'une ressource, ou nom déduit de `scope`.
fn title(root: &Path, manifest: &Manifest, scope: &str) -> Result<String, CodegenError> {
    let (module, name) = scope.split_once('.').unwrap_or(("", scope));
    let style = manifest.architecture().code;
    let resources = manifest.modules().get(module);
    for resource in resources.into_iter().flat_map(|module| &module.resources) {
        let path = layer_file(root, module, style, |layout| layout.http, resource);
        let Some(path) = path else { continue };
        let mut reader = Reader::default();
        reader.visit_file(&contract::parse(root, &path)?);
        if !reader.0.iter().any(|used| self::scope(used) == Some(scope)) {
            continue;
        }
        if let Some(screen) = navigation::screen(root, module, style, resource)? {
            return Ok(screen.title);
        }
    }
    let text = name.replace(['_', '-', '.'], " ");
    let mut letters = text.chars();
    let first = letters.next().map(|letter| letter.to_ascii_uppercase());
    Ok(first.into_iter().chain(letters).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refuse_un_droit_mal_ecrit() {
        assert_eq!(scope("stock.articles.voir"), Some("stock.articles"));
        assert_eq!(scope("rapports.voir"), Some("rapports"));
        let long = format!("a.{}", "b".repeat(MAXIMUM_LENGTH));
        for text in ["voir", "", ".voir", "a..voir", "A.voir", "a.\") %}", &long] {
            assert_eq!(scope(text), None, "{text}");
        }
    }

    #[test]
    fn lit_les_droits_sans_les_commentaires() {
        let code = r#"
            // Access::Permission("a.commentaire")
            const READ: Access = Access::Permission("a.voir");
            fn routes() { Routes::new().get("/", access::Access::Permission("a.publier"), x) }
            const ROLE: Access = Access::Role("a.role");
        "#;
        let mut reader = Reader::default();
        reader.visit_file(&syn::parse_file(code).unwrap());
        assert_eq!(reader.0, ["a.voir", "a.publier"]);
    }
}
