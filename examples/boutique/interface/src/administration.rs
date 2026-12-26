//! Présentation de l'espace d'administration.
//!
//! Chaque ressource y apparaît seule. Ce fichier sert à choisir une icône, des colonnes ou des
//! titres dans un formulaire :
//!
//! ```text
//! use imbolo_admin::{Icon, Settings};
//!
//! Settings::new().resource("catalogue.produits", |produits| {
//!     produits
//!         .icon(Icon::Package)
//!         .columns(&["nom", "prix", "stock"])
//!         .section("Prix et stock", &["prix", "stock"])
//! })
//! ```

use imbolo_admin::Settings;

/// Réglages lus au démarrage.
pub fn settings() -> Settings {
    Settings::new()
        .title("Boutique témoin")
        .resource("catalogue.produits", |produits| {
            produits
                .columns(&["nom", "categorie_id", "prix", "stock", "etat"])
                .alert("etat", &["en_pause"])
                .section("Prix et stock", &["prix", "stock", "etat"])
                .section(
                    "Description",
                    &["matiere", "couleur", "parution", "fabricant"],
                )
        })
        .resource("commandes.commandes", |commandes| {
            commandes.columns(&["reference", "article", "quantite", "total", "passee_le"])
        })
}
