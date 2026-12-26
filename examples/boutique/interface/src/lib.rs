//! Pages communes : gabarit, composants, styles, accueil et erreurs.

pub mod project;
mod theme;

use askama::Template;
use axum::response::Redirect;
use imbolo_runtime::Result;
use imbolo_runtime::access::{Access, Routes};
use imbolo_runtime::page::{ErrorView, Frame, ICONS, go_to};

/// Un seul fichier à charger. L'ordre compte : le projet passe après la bibliothèque du thème.
const STYLES: &str = concat!(
    include_str!("../styles/theme.css"),
    include_str!("../styles/tokens.css"),
    include_str!("../styles/base.css"),
    include_str!("../styles/composants.css"),
    include_str!("../styles/boutique.css"),
);

const ICON: &str = include_str!("../styles/icone.svg");
/// Mot de passe visible à la demande et code à 6 chiffres.
const INPUT_SCRIPT: &str = include_str!("../scripts/saisie.js");
const NIGHT_ICON: &str = include_str!("../styles/icone-nuit.svg");

#[derive(Template)]
#[template(path = "erreur.html")]
struct Failure<'a> {
    frame: Frame,
    error: &'a ErrorView,
}

/// Accueil et fichiers publics.
pub fn routes() -> Routes {
    let routes = Routes::new()
        .page("/", Access::Public, home)
        .asset("/styles.css", "text/css; charset=utf-8", STYLES)
        .asset("/saisie.js", "text/javascript; charset=utf-8", INPUT_SCRIPT)
        .asset("/icones.svg", "image/svg+xml", ICONS)
        .asset("/icone.svg", "image/svg+xml", ICON)
        .asset("/icone-nuit.svg", "image/svg+xml", NIGHT_ICON);
    let images = theme::IMAGES.iter();
    images.fold(routes, |routes, (path, image)| {
        routes.asset(path, "image/svg+xml", image)
    })
}

/// La boutique s'ouvre sur ses produits.
async fn home() -> Result<Redirect> {
    go_to("/catalogue/pages/produits")
}

/// Page affichée à la place d'une erreur.
#[must_use]
pub fn error(view: &ErrorView) -> String {
    let page = Failure {
        frame: Frame::of_error(view),
        error: view,
    };
    // Sans page, le message reste lisible.
    page.render().unwrap_or_else(|_| view.message.clone())
}
pub mod administration;
