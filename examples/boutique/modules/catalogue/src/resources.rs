//! Ressources du module, listées dans `fw.toml`. Fichier généré par fw, ne pas modifier.

use imbolo_data::migration::Migrations;
use imbolo_data::sea_orm::DatabaseConnection;
use imbolo_runtime::access::Routes;

pub fn routes(database: &DatabaseConnection) -> Routes {
    Routes::new()
        .merge(produit_routes(database))
        .merge(categorie_routes(database))
        .merge(etiquette_routes(database))
}

fn produit_routes(database: &DatabaseConnection) -> Routes {
    let produit = crate::application::produit::service(
        crate::adapters::persistence::produit::repository(database.clone()),
    );
    Routes::new()
        .nest(
            crate::adapters::http::produit::PATH,
            crate::adapters::http::produit::routes(produit.clone()),
        )
        .nest(
            crate::adapters::http::produit_pages::PATH,
            crate::adapters::http::produit_pages::routes(produit),
        )
}

fn categorie_routes(database: &DatabaseConnection) -> Routes {
    let categorie = crate::application::categorie::service(
        crate::adapters::persistence::categorie::repository(database.clone()),
    );
    Routes::new()
        .nest(
            crate::adapters::http::categorie::PATH,
            crate::adapters::http::categorie::routes(categorie.clone()),
        )
        .nest(
            crate::adapters::http::categorie_pages::PATH,
            crate::adapters::http::categorie_pages::routes(categorie),
        )
}

fn etiquette_routes(database: &DatabaseConnection) -> Routes {
    let etiquette = crate::application::etiquette::service(
        crate::adapters::persistence::etiquette::repository(database.clone()),
    );
    Routes::new()
        .nest(
            crate::adapters::http::etiquette::PATH,
            crate::adapters::http::etiquette::routes(etiquette.clone()),
        )
        .nest(
            crate::adapters::http::etiquette_pages::PATH,
            crate::adapters::http::etiquette_pages::routes(etiquette),
        )
}

pub fn migrations() -> Migrations {
    std::iter::empty()
        .chain(crate::adapters::persistence::produit::migrations())
        .chain(crate::adapters::persistence::categorie::migrations())
        .chain(crate::adapters::persistence::etiquette::migrations())
        .collect()
}
