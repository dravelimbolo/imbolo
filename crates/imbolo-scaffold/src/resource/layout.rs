//! Ce que montrent une liste et la fiche d'un élément, dans les pages et dans les clients.

use super::{Field, FieldType, Resource, TextFormat};

/// Au-delà, les colonnes serrées coupent les mots. La fiche montre le reste.
const MAXIMUM_COLUMNS: usize = 5;
/// Colonnes d'une liste montrée en tuiles.
const MAXIMUM_TILE: usize = 2;
/// Valeurs montrées sous le nom d'une image.
const MAXIMUM_FACTS: usize = 2;

/// Texte qui nomme un élément : le premier texte obligatoire.
pub(super) fn title_field(resource: &Resource) -> Option<&Field> {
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

/// Forme de la liste.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Shape {
    /// Images des éléments.
    Pictures,
    /// Un nom et une valeur au plus : un tableau serait presque vide.
    Tiles,
    Table,
}

pub(crate) fn shape(resource: &Resource) -> Shape {
    if !resource.files.is_empty() {
        Shape::Pictures
    } else if title_field(resource).is_some() && columns(resource).len() <= MAXIMUM_TILE {
        Shape::Tiles
    } else {
        Shape::Table
    }
}

/// Valeur écrite sous le nom d'une tuile.
pub(super) fn tile_field(resource: &Resource) -> Option<&Field> {
    columns(resource).into_iter().nth(1)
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
pub(super) fn amount(resource: &Resource) -> Option<&Field> {
    let mut fields = resource.fields.iter();
    fields.find(|field| field.kind == FieldType::Decimal)
}

/// Autres valeurs courtes : un état, un nombre, un lien ou une date.
pub(super) fn facts(resource: &Resource) -> impl Iterator<Item = &Field> {
    let is_short = |field: &&Field| {
        field.is_format(TextFormat::Choice)
            || matches!(
                field.kind,
                FieldType::Integer | FieldType::Date | FieldType::Link
            )
    };
    resource.fields.iter().filter(is_short).take(MAXIMUM_FACTS)
}

/// Vrai si une valeur a besoin du titre de sa colonne : un nombre, oui ou non, plusieurs noms.
pub(super) fn needs_label(field: &Field) -> bool {
    !stands_alone(field) && value_icon(field).is_none() && field.kind != FieldType::Text
}

/// Une valeur qui se comprend seule n'a pas de libellé.
pub(super) fn stands_alone(field: &Field) -> bool {
    field.is_format(TextFormat::Choice) || field.kind == FieldType::Link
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
