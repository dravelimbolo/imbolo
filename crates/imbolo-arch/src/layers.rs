//! Couches de chaque organisation et ce qu'elles ne peuvent pas utiliser.

use imbolo_manifest::CodeStyle;

/// Bibliothèques techniques, réservées aux couches extérieures.
pub(crate) const TECHNICAL: [&str; 13] = [
    "askama",
    "axum",
    "imbolo_data",
    "imbolo_mail",
    "imbolo_template",
    "hyper",
    "lettre",
    "mongodb",
    "reqwest",
    "sea_orm",
    "sqlx",
    "tower",
    "tower_http",
];
const DATABASE: [&str; 4] = ["imbolo_data", "mongodb", "sea_orm", "sqlx"];
const WEB: [&str; 4] = ["axum", "hyper", "tower", "tower_http"];

/// Interdictions d'une couche.
pub(crate) struct Layer {
    name: &'static str,
    pub layers: &'static [&'static str],
    pub crates: &'static [&'static str],
}

const fn layer(
    name: &'static str,
    layers: &'static [&'static str],
    crates: &'static [&'static str],
) -> Layer {
    Layer {
        name,
        layers,
        crates,
    }
}

const HEXAGONAL: [Layer; 3] = [
    layer("domain", &["application", "adapters"], &TECHNICAL),
    layer("application", &["adapters"], &TECHNICAL),
    layer("adapters", &[], &[]),
];

const N_TIERS: [Layer; 4] = [
    layer(
        "models",
        &["repositories", "services", "controllers"],
        &TECHNICAL,
    ),
    layer("repositories", &["services", "controllers"], &WEB),
    layer("services", &["controllers"], &TECHNICAL),
    layer("controllers", &["repositories"], &DATABASE),
];

const fn all(style: CodeStyle) -> &'static [Layer] {
    match style {
        CodeStyle::Hexagonal => &HEXAGONAL,
        CodeStyle::NTiers => &N_TIERS,
    }
}

/// Couche de ce nom dans l'organisation du projet.
pub(crate) fn find(style: CodeStyle, name: &str) -> Option<&'static Layer> {
    all(style).iter().find(|layer| layer.name == name)
}

/// Organisation à laquelle appartient un dossier que le projet n'utilise pas.
///
/// Sans ce contrôle, une couche mal nommée ne serait soumise à aucune règle.
pub(crate) fn foreign(style: CodeStyle, name: &str) -> Option<CodeStyle> {
    let mut others = CodeStyle::ALL.into_iter().filter(|other| *other != style);
    others.find(|other| find(*other, name).is_some())
}
