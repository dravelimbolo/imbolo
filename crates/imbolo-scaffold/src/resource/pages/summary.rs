//! Textes communs aux deux syntaxes des pages.

use super::super::layout::{amount, facts, stands_alone, tile_field, title_field};
use super::{Field, Resource, displayed, text};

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

/// Valeur écrite sous le nom d'une tuile.
pub(super) fn tile_fact(resource: &Resource) -> String {
    tile_field(resource).map_or_else(String::new, |field| {
        format!("<span class=\"objet-faits\">{}</span>", fact(field))
    })
}

fn fact(field: &Field) -> String {
    let value = displayed(field);
    if stands_alone(field) {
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
