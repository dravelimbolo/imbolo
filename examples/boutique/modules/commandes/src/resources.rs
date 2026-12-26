//! Ressources du module, listées dans `fw.toml`. Fichier généré par fw, ne pas modifier.

use imbolo_data::migration::Migrations;
use imbolo_data::sea_orm::DatabaseConnection;
use imbolo_runtime::access::Routes;

pub fn routes(database: &DatabaseConnection) -> Routes {
    Routes::new().merge(commande_routes(database))
}

fn commande_routes(database: &DatabaseConnection) -> Routes {
    let commande = crate::application::commande::service(
        crate::adapters::persistence::commande::repository(database.clone()),
    );
    Routes::new()
        .nest(
            crate::adapters::http::commande::PATH,
            crate::adapters::http::commande::routes(commande.clone()),
        )
        .nest(
            crate::adapters::http::commande_pages::PATH,
            crate::adapters::http::commande_pages::routes(commande),
        )
}

pub fn migrations() -> Migrations {
    std::iter::empty()
        .chain(crate::adapters::persistence::commande::migrations())
        .collect()
}
