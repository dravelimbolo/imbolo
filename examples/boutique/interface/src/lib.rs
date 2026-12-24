//! Cadre des pages, styles, dessins et erreurs de la boutique.

pub mod project;

use askama::Template;
use axum::response::Redirect;
use imbolo_runtime::Result;
use imbolo_runtime::access::{Access, Routes};
use imbolo_runtime::page::{ErrorView, go_to};

/// Un seul fichier à charger.
const STYLES: &str = concat!(
    include_str!("../styles/tokens.css"),
    include_str!("../styles/base.css"),
    include_str!("../styles/boutique.css"),
);
const ICON: &str = include_str!("../styles/icone.svg");
/// La boutique s'ouvre sur son catalogue.
const HOME: &str = "/catalogue/pages/produits";

macro_rules! images {
    ($($name:literal),* $(,)?) => {
        [$((
            concat!("/images/", $name, ".svg"),
            include_str!(concat!("../styles/images/", $name, ".svg")),
        )),*]
    };
}

const IMAGES: [(&str, &str); 14] = images![
    "arrow-left",
    "arrow-right",
    "chaise",
    "circle-check",
    "erreur",
    "etagere",
    "lampe",
    "liste-vide",
    "rive",
    "rive-nuit",
    "symbole-nuit",
    "tapis",
    "theiere",
    "vase",
];

#[derive(Template)]
#[template(path = "erreur.html")]
struct Failure<'a> {
    error: &'a ErrorView,
}

/// Entrée de la boutique et fichiers publics.
pub fn routes() -> Routes {
    let routes = Routes::new()
        .page("/", Access::Public, home)
        .asset("/styles.css", "text/css; charset=utf-8", STYLES)
        .asset("/icone.svg", "image/svg+xml", ICON);
    IMAGES.into_iter().fold(routes, |routes, (path, image)| {
        routes.asset(path, "image/svg+xml", image)
    })
}

async fn home() -> Result<Redirect> {
    go_to(HOME)
}

/// Page affichée à la place d'une erreur.
#[must_use]
pub fn error(view: &ErrorView) -> String {
    let page = Failure { error: view };
    // Sans page, le message reste lisible.
    page.render().unwrap_or_else(|_| view.message.clone())
}
