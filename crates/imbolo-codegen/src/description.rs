//! Commentaires écrits par `fw` dans le code d'une ressource, puis relus.
//!
//! Ils gardent ce que les types de Rust ne disent pas : la forme d'un texte, un libellé, une aide.

use syn::{Attribute, Expr, ExprLit, Lit};

/// Type et attributs d'un champ, comme `text,max=80`.
pub const FIELD: &str = "Champ : ";
/// Libellé d'un champ.
pub const LABEL: &str = "Libellé : ";
/// Aide affichée sous un champ.
pub const HINT: &str = "Aide : ";
/// Libellés d'une ressource, au singulier puis au pluriel.
pub const RESOURCE: &str = "Libellés : ";
/// Lien vers un élément.
pub const LINK: &str = "Identifiant de ";
/// Liens vers plusieurs éléments.
pub const LINKS: &str = "Identifiants de ";

/// Lignes de la description, sans espaces autour.
#[must_use]
pub fn comments(attributes: &[Attribute]) -> Vec<String> {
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

/// Texte qui suit ce début, sans le point final.
pub(crate) fn after<'a>(comments: &'a [String], start: &str) -> Option<&'a str> {
    let text = comments.iter().find_map(|text| text.strip_prefix(start))?;
    let text = text.strip_suffix('.').unwrap_or(text).trim();
    (!text.is_empty()).then_some(text)
}
