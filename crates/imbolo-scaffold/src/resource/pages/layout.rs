//! Ce que montre une liste et la fiche d'un élément, avec les deux syntaxes.

use super::{Field, FieldType, Resource, TextFormat, displayed, text};

/// Au-delà, les colonnes serrées coupent les mots. La fiche montre le reste.
const MAXIMUM_COLUMNS: usize = 5;
/// Colonnes d'une liste montrée en tuiles.
const MAXIMUM_TILE: usize = 2;
/// Valeurs montrées sous le nom d'une image.
const MAXIMUM_FACTS: usize = 2;

/// Texte qui nomme un élément : le premier texte obligatoire.
fn title_field(resource: &Resource) -> Option<&Field> {
    resource.fields.iter().find(|field| {
        let format = field.details.format;
        field.kind == FieldType::Text
            && !field.optional
            && !matches!(
                format,
                TextFormat::Long | TextFormat::Color | TextFormat::Choice
            )
    })
}

fn is_title(resource: &Resource, field: &Field) -> bool {
    title_field(resource).is_some_and(|title| title.name == field.name)
}

/// Nom d'un élément, ou son type et son numéro.
pub(super) fn title(resource: &Resource) -> String {
    title_field(resource).map_or_else(
        || "{{ frame.t(\"{{label}}\") }} {{ item.id }}".to_owned(),
        displayed,
    )
}

/// Dessin d'un élément.
pub(super) fn item_icon(resource: &Resource) -> String {
    let icon = "frame.resource_icon(ICON, TITLE)";
    title_field(resource).map_or_else(
        || icon.to_owned(),
        |field| format!("frame.item_icon(item.content.{}, {icon})", field.name),
    )
}

/// Forme de la liste.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Shape {
    /// Images des éléments.
    Pictures,
    /// Un nom et une valeur au plus : un tableau serait presque vide.
    Tiles,
    Table,
}

pub(super) fn shape(resource: &Resource) -> Shape {
    if !resource.files.is_empty() {
        Shape::Pictures
    } else if title_field(resource).is_some() && columns(resource).len() <= MAXIMUM_TILE {
        Shape::Tiles
    } else {
        Shape::Table
    }
}

/// Valeur écrite sous le nom d'une tuile.
pub(super) fn tile_fact(resource: &Resource) -> String {
    let field = columns(resource).into_iter().nth(1);
    field.map_or_else(String::new, |field| {
        format!("<span class=\"objet-faits\">{}</span>", fact(field))
    })
}

/// Dessin placé devant une valeur qui se reconnaît à sa forme.
pub(super) fn value_icon(field: &Field) -> Option<&'static str> {
    match field.kind {
        FieldType::Date | FieldType::Instant => Some("calendar"),
        FieldType::Time => Some("clock"),
        FieldType::Text => match field.details.format {
            TextFormat::Email => Some("mail"),
            TextFormat::Url => Some("globe"),
            TextFormat::Phone => Some("phone"),
            _ => None,
        },
        _ => None,
    }
}

/// Colonnes d'un tableau.
pub(super) fn columns(resource: &Resource) -> Vec<&Field> {
    let title = title_field(resource);
    let others = resource.fields.iter();
    let others = others.filter(|field| field.is_listed() && !is_title(resource, field));
    title
        .into_iter()
        .chain(others)
        .take(MAXIMUM_COLUMNS)
        .collect()
}

/// Montant mis en avant à côté du nom.
fn amount(resource: &Resource) -> Option<&Field> {
    let mut fields = resource.fields.iter();
    fields.find(|field| field.kind == FieldType::Decimal)
}

/// Autres valeurs courtes : un état, un nombre, un lien ou une date.
fn facts(resource: &Resource) -> impl Iterator<Item = &Field> {
    let is_short = |field: &&Field| {
        field.is_format(TextFormat::Choice)
            || matches!(
                field.kind,
                FieldType::Integer | FieldType::Date | FieldType::Link
            )
    };
    resource.fields.iter().filter(is_short).take(MAXIMUM_FACTS)
}

/// Une valeur qui se comprend seule n'a pas de libellé.
fn fact(field: &Field) -> String {
    let value = displayed(field);
    if field.is_format(TextFormat::Choice) || field.kind == FieldType::Link {
        format!("<span>{value}</span>")
    } else {
        format!("<span>{} {value}</span>", text(field))
    }
}

/// Montant et valeurs courtes, sur des lignes qui commencent par `margin`.
pub(super) fn summary(resource: &Resource, margin: &str) -> String {
    let amount = amount(resource).map(|field| {
        let (label, value) = (text(field), displayed(field));
        format!("{margin}<span class=\"objet-montant\"><span class=\"lu\">{label}</span> {value}</span>\n")
    });
    let facts: Vec<_> = facts(resource).map(fact).collect();
    let facts = (!facts.is_empty()).then(|| {
        format!(
            "{margin}<span class=\"objet-faits\">{}</span>\n",
            facts.join(" ")
        )
    });
    amount.into_iter().chain(facts).collect()
}

/// Longs textes, lus avant les autres valeurs.
pub(super) fn long_texts(resource: &Resource) -> impl Iterator<Item = &Field> {
    let fields = resource.fields.iter();
    fields.filter(|field| field.is_format(TextFormat::Long))
}

/// Valeurs de la fiche, sans celles que son entête montre déjà.
pub(super) fn details(resource: &Resource) -> impl Iterator<Item = &Field> {
    let has_picture = !resource.files.is_empty();
    let shown: Vec<_> = amount(resource)
        .into_iter()
        .chain(facts(resource))
        .collect();
    resource.fields.iter().filter(move |field| {
        let is_shown = has_picture && shown.contains(field);
        field.is_listed() && !is_title(resource, field) && !is_shown
    })
}
