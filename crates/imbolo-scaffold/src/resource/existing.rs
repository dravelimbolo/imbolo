//! Lecture d'une ressource déjà créée.

use std::fs;
use std::path::Path;

use imbolo_manifest::{Database, Manifest};
use quote::ToTokens;
use syn::{Attribute, Expr, ExprLit, Item, ItemStruct, Lit};

use super::{Attachment, Details, Field, FieldType, Resource, TextFormat, labels, rules};
use crate::ScaffoldError;

/// Début de la description d'un lien dans la requête de l'API.
pub(super) const LINK: &str = "Identifiant de ";
/// Comme [`LINK`], pour plusieurs éléments.
pub(super) const LINKS: &str = "Identifiants de ";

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
        let labels = request(&syntax).map(|item| labels::read_resource(&comments(&item.attrs)));
        find(&syntax).map(|(name, plural, is_public, fields)| Self {
            name,
            plural,
            module: module.to_owned(),
            database: database.unwrap_or(Database::Sqlite),
            is_public,
            fields,
            files: files(&syntax),
            labels: labels.unwrap_or_default(),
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
        ["Option<imbolo_runtime::file::FileInfo>", "Option<FileInfo>"].contains(&kind.as_str())
    });
    let file = |field: &syn::Field| {
        Some(Attachment {
            name: field.ident.as_ref()?.to_string(),
            label: labels::read_field(&comments(&field.attrs)),
        })
    };
    fields.filter_map(file).collect()
}

fn request(syntax: &syn::File) -> Option<&ItemStruct> {
    syntax.items.iter().find_map(|item| match item {
        Item::Struct(item) if item.ident.to_string().ends_with("Request") => Some(item),
        _ => None,
    })
}

/// Lignes de la description, sans espaces autour.
fn comments(attributes: &[Attribute]) -> Vec<String> {
    let line = |attribute: &Attribute| {
        let value = &attribute.meta.require_name_value().ok()?.value;
        match value {
            Expr::Lit(ExprLit {
                lit: Lit::Str(text),
                ..
            }) => Some(text.value().trim().to_owned()),
            _ => None,
        }
    };
    attributes.iter().filter_map(line).collect()
}

fn find(syntax: &syn::File) -> Option<(String, String, bool, Vec<Field>)> {
    let request = request(syntax)?;
    let name = request.ident.to_string();
    let name = name.strip_suffix("Request")?.to_owned();
    let fields: Option<Vec<_>> = request.fields.iter().map(field).collect();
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
    // Avant les droits par ressource, une seule règle couvrait toutes les écritures.
    let write = constant(syntax, "CREATE")
        .or_else(|| constant(syntax, "WRITE"))?
        .to_token_stream()
        .to_string();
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
    let comments = comments(&field.attrs);
    let label = labels::read_field(&comments);
    let mut details = specified(&comments, inner.is_some());
    details.hint = labels::read_hint(&comments);
    if let Some((name, target)) = link(field, "_ids", LINKS).filter(|_| text == "Vec<i64>") {
        let links = Field::links(&name, &target).ok()?;
        return Some(Field {
            label,
            details,
            ..links
        });
    }
    if let Some((name, target)) = link(field, "_id", LINK) {
        let link = Field::link(&name, &target, inner.is_some()).ok()?;
        return Some(Field {
            label,
            details,
            ..link
        });
    }
    let name = inner.unwrap_or(&text);
    let (name, scale) = match name.split_once("Decimal<") {
        Some((_, scale)) => ("Decimal", scale.trim_end_matches('>').parse().ok()),
        None => (name, None),
    };
    if name == "Decimal" {
        // Deux chiffres sont le choix habituel : il ne s'écrit pas.
        details.scale = Some(scale?).filter(|scale| *scale != 2 || details.scale.is_some());
    }
    let kind = match name {
        "Decimal" => FieldType::Decimal,
        "imbolo_runtime::time::Time" | "Time" => FieldType::Time,
        "String" => FieldType::Text,
        "i64" => FieldType::Integer,
        "bool" => FieldType::Boolean,
        "imbolo_runtime::time::Date" | "Date" => FieldType::Date,
        "imbolo_runtime::time::Instant" | "Instant" => FieldType::Instant,
        _ => return None,
    };
    if kind != FieldType::Text && details.format != TextFormat::Plain {
        details = Details::default();
    }
    Some(Field {
        name: field.ident.as_ref()?.to_string(),
        kind,
        optional: inner.is_some(),
        target: None,
        label,
        details,
    })
}

/// Attributs gardés dans la description. Un commentaire modifié à la main rend un champ simple.
fn specified(comments: &[String], is_optional: bool) -> Details {
    let text = comments
        .iter()
        .find_map(|text| text.strip_prefix(rules::FIELD));
    let text = text.map(|text| text.strip_suffix('.').unwrap_or(text));
    let field = text.and_then(|text| {
        let (kind, attributes) = text.split_once(',').unwrap_or((text, ""));
        let comma = if attributes.is_empty() { "" } else { "," };
        let suffix = if is_optional { "?" } else { "" };
        format!("champ:{kind}{suffix}{comma}{attributes}")
            .parse::<Field>()
            .ok()
    });
    field.map(|field| field.details).unwrap_or_default()
}

/// Un lien se reconnaît à sa description, publiée aussi dans la documentation de l'API.
fn link(field: &syn::Field, suffix: &str, start: &str) -> Option<(String, String)> {
    let name = field.ident.as_ref()?.to_string();
    let name = name.strip_suffix(suffix)?;
    let comments = comments(&field.attrs);
    let target = comments.iter().find_map(|text| text.strip_prefix(start))?;
    Some((name.to_owned(), target.trim_end_matches('.').to_owned()))
}
