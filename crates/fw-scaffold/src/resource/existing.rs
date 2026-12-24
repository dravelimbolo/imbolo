//! Lecture d'une ressource déjà créée.

use std::fs;
use std::path::Path;

use fw_manifest::{Database, Manifest};
use quote::ToTokens;
use syn::{Expr, Item, Lit};

use super::{Attachment, Field, FieldType, Resource};
use crate::ScaffoldError;

/// Début de la description d'un lien dans la requête de l'API.
pub(super) const LINK: &str = "Identifiant de ";

impl Resource {
    /// Retrouve les champs dans la requête de l'API, et les fichiers dans sa réponse.
    ///
    /// Rend `None` si le développeur a écrit cette requête autrement que `fw`.
    pub(crate) fn read(
        root: &Path,
        manifest: &Manifest,
        module: &str,
        snake_name: &str,
    ) -> Result<Option<Self>, ScaffoldError> {
        let layout = manifest.architecture().code.layout();
        let path = Path::new("modules").join(module).join("src");
        let path = path.join(layout.http).join(format!("{snake_name}.rs"));
        let text = fs::read_to_string(root.join(&path)).map_err(|source| ScaffoldError::Io {
            path: path.clone(),
            source,
        })?;
        let database = manifest.modules()[module].database;
        Ok(Self::parse(&text, module, database))
    }

    /// Comme `read`, pour un texte déjà lu.
    pub(crate) fn parse(text: &str, module: &str, database: Option<Database>) -> Option<Self> {
        let syntax = syn::parse_file(text).ok()?;
        find(&syntax).map(|(name, plural, is_public, fields)| Self {
            name,
            plural,
            module: module.to_owned(),
            database: database.unwrap_or(Database::Sqlite),
            is_public,
            fields,
            files: files(&syntax),
        })
    }
}

fn files(syntax: &syn::File) -> Vec<Attachment> {
    let fields = syntax.items.iter().find_map(|item| match item {
        Item::Struct(item) if item.ident.to_string().ends_with("Response") => Some(&item.fields),
        _ => None,
    });
    let fields = fields.into_iter().flatten().filter(|field| {
        let kind = field.ty.to_token_stream().to_string().replace(' ', "");
        ["Option<fw_runtime::file::FileInfo>", "Option<FileInfo>"].contains(&kind.as_str())
    });
    let names = fields.filter_map(|field| field.ident.as_ref());
    names
        .map(|name| Attachment {
            name: name.to_string(),
        })
        .collect()
}

fn find(syntax: &syn::File) -> Option<(String, String, bool, Vec<Field>)> {
    let request = syntax.items.iter().find_map(|item| match item {
        Item::Struct(item) => {
            let name = item.ident.to_string();
            name.strip_suffix("Request")
                .map(|name| (name.to_owned(), &item.fields))
        }
        _ => None,
    });
    let (name, fields) = request?;
    let fields: Option<Vec<_>> = fields.iter().map(field).collect();
    let fields = fields.filter(|fields| !fields.is_empty())?;
    let Expr::Lit(path) = constant(syntax, "PATH")? else {
        return None;
    };
    let Lit::Str(path) = &path.lit else {
        return None;
    };
    let plural = path.value().trim_start_matches('/').to_owned();
    // Il devient un nom de dossier dans le client.
    let is_plain = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || "_-".contains(c);
    if plural.is_empty() || !plural.chars().all(is_plain) {
        return None;
    }
    let write = constant(syntax, "WRITE")?.to_token_stream().to_string();
    Some((name, plural, write.ends_with("Public"), fields))
}

fn constant<'a>(syntax: &'a syn::File, name: &str) -> Option<&'a Expr> {
    syntax.items.iter().find_map(|item| match item {
        Item::Const(item) if item.ident == name => Some(&*item.expr),
        _ => None,
    })
}

fn field(field: &syn::Field) -> Option<Field> {
    let text = field.ty.to_token_stream().to_string().replace(' ', "");
    let inner = text
        .strip_prefix("Option<")
        .and_then(|text| text.strip_suffix('>'));
    if let Some((name, target)) = link(field) {
        return Field::link(&name, &target, inner.is_some()).ok();
    }
    let kind = match inner.unwrap_or(&text) {
        "String" => FieldType::Text,
        "i64" => FieldType::Integer,
        "bool" => FieldType::Boolean,
        "fw_runtime::time::Date" | "Date" => FieldType::Date,
        "fw_runtime::time::Instant" | "Instant" => FieldType::Instant,
        _ => return None,
    };
    Some(Field {
        name: field.ident.as_ref()?.to_string(),
        kind,
        optional: inner.is_some(),
        target: None,
    })
}

/// Un lien se reconnaît à sa description, publiée aussi dans la documentation de l'API.
fn link(field: &syn::Field) -> Option<(String, String)> {
    let name = field.ident.as_ref()?.to_string();
    let name = name.strip_suffix("_id")?;
    let target = field.attrs.iter().find_map(|attribute| {
        let value = &attribute.meta.require_name_value().ok()?.value;
        let Expr::Lit(value) = value else { return None };
        let Lit::Str(text) = &value.lit else {
            return None;
        };
        let text = text.value();
        text.trim().strip_prefix(LINK).map(ToOwned::to_owned)
    })?;
    Some((name.to_owned(), target.trim_end_matches('.').to_owned()))
}
