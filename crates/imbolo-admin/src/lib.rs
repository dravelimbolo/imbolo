//! Espace d'administration : une liste, un formulaire et une suppression pour chaque ressource.
//!
//! Les écrans appellent l'API du projet avec la session de la personne. Les règles de chaque
//! adresse s'appliquent donc comme à tout autre client, au même endroit.

mod accounts;
mod bulk;
mod change;
mod delete;
mod door;
mod file;
mod form;
mod groups;
mod home;
mod icon;
mod input;
mod journal;
mod list;
mod resource;
mod rights;
mod settings;
mod shell;
mod value;

use std::sync::Arc;

use axum::Router;
use axum::extract::FromRef;
use axum::middleware::from_fn_with_state;
use imbolo_runtime::access::{Access, Guard, Routes};
use imbolo_runtime::page::Site;

pub use icon::Icon;
pub use resource::{Field, Kind, Resource, Rules};
pub use settings::{Presentation, Settings};

/// Adresse de l'espace.
pub const PATH: &str = "/administration";
/// Droit d'ouvrir l'espace. Il ne donne aucun droit sur les ressources.
pub const PERMISSION: &str = "administration.ouvrir";

const OPEN: Access = Access::Permission(PERMISSION);

/// Ce que partagent tous les écrans.
#[derive(Clone)]
pub(crate) struct Admin(Arc<Inner>);

struct Inner {
    site: Site,
    title: &'static str,
    resources: &'static [Resource],
    settings: Settings,
}

/// Écrans d'une ressource.
#[derive(Clone)]
pub(crate) struct Here {
    admin: Admin,
    resource: &'static Resource,
}

impl FromRef<Here> for Admin {
    fn from_ref(here: &Here) -> Self {
        here.admin.clone()
    }
}

/// Espace d'administration, avec ses propres pages de connexion et de refus. Appelé par le
/// câblage généré.
pub fn router(
    site: Site,
    project: &'static str,
    resources: &'static [Resource],
    settings: Settings,
    guard: Guard,
) -> Router {
    settings.check(resources);
    let settings = accounts::present(settings);
    let admin = Admin(Arc::new(Inner {
        site,
        title: settings.name(project),
        resources,
        settings,
    }));
    let common = home::routes().merge(door::routes());
    let common = common.with_state(admin.clone());
    let routes = resources.iter().fold(common, |routes, resource| {
        let here = Here {
            admin: admin.clone(),
            resource,
        };
        let pages = list::routes(resource.page)
            .merge(form::routes(resource.page))
            .merge(file::routes(resource.page))
            .merge(delete::routes(resource.page))
            .merge(bulk::routes(resource.page))
            .merge(change::routes(resource.page))
            .merge(journal::routes(resource.page));
        routes.merge(pages.with_state(here))
    });
    let accounts =
        accounts::RESOURCES
            .iter()
            .zip([accounts::routes(), groups::routes(), Routes::new()]);
    let routes = accounts.fold(routes, |routes, (resource, pages)| {
        let admin = admin.clone();
        let pages = pages.merge(list::routes(resource.page));
        routes.merge(pages.with_state(Here { admin, resource }))
    });
    // Chaque écran appelle l'API, qui note déjà : une action ne compte qu'une fois.
    let router = routes.into_router(guard.without_journal());
    router.layer(from_fn_with_state(admin, door::present))
}

#[cfg(test)]
mod tests_support {
    use super::{Access, Resource, Rules};

    pub const RESOURCE: Resource = Resource {
        name: "catalogue.produits",
        group: "Catalogue",
        title: "Produits",
        page: "/administration/catalogue/produits",
        api: "/catalogue/produits",
        access: Rules {
            read: Access::Public,
            create: Access::Public,
            update: Access::Public,
            delete: Access::Public,
        },
        fields: &[],
        sorts: &[],
        criteria: &[],
    };
}
