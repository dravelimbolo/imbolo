//! Cadre commun : barre, menu, thème et fil d'Ariane.

use std::convert::Infallible;
use std::fmt::Display;

use axum::extract::{FromRef, FromRequestParts};
use axum::http::HeaderMap;
use axum::http::request::Parts;
use imbolo_runtime::access::cookie::read_preference;
use imbolo_runtime::page::Frame;

use crate::resource::Resource;
use crate::{Admin, PATH, accounts};

/// Préférence d'affichage. Sans elle, l'espace est sombre.
pub(crate) const THEME: &str = "theme_administration";
pub(crate) const LIGHT: &str = "clair";

/// Cadre d'une page.
pub(crate) struct Shell {
    pub(crate) frame: Frame,
    pub(crate) site: &'static str,
    pub(crate) is_light: bool,
    pub(crate) menu: Vec<Group>,
    /// Page à rouvrir après un changement de thème.
    pub(crate) here: String,
    pub(crate) is_home: bool,
}

/// Ressources d'un module.
pub(crate) struct Group {
    pub(crate) title: &'static str,
    pub(crate) items: Vec<Item>,
    /// Vrai pour le groupe déplié dans le menu.
    pub(crate) is_open: bool,
}

/// Ressource que la personne peut lire.
#[derive(Clone, Copy)]
pub(crate) struct Item {
    pub(crate) title: &'static str,
    pub(crate) page: &'static str,
    pub(crate) api: &'static str,
    pub(crate) icon: &'static str,
    /// Vrai si la personne peut ajouter.
    pub(crate) can_add: bool,
}

impl Shell {
    /// Traduit une phrase, avec sa valeur à la place de `{}`.
    pub(crate) fn with(&self, text: &str, value: impl Display) -> String {
        self.frame.t(text.replace("{}", &value.to_string()))
    }
}

fn menu(admin: &Admin, frame: &Frame) -> Vec<Group> {
    let mut groups: Vec<Group> = Vec::new();
    let readable = admin.0.resources.iter().chain(accounts::RESOURCES);
    for resource in readable.filter(|resource| frame.allows(resource.access.read)) {
        let item = item(admin, frame, resource);
        match groups
            .iter_mut()
            .find(|group| group.title == resource.group)
        {
            Some(group) => group.items.push(item),
            None => groups.push(Group {
                title: resource.group,
                items: vec![item],
                is_open: false,
            }),
        }
    }
    let is_open = |group: &Group| group.items.iter().any(|item| frame.is_current(item.page));
    let open = groups.iter().position(is_open).unwrap_or(0);
    if let Some(group) = groups.get_mut(open) {
        group.is_open = true;
    }
    groups
}

fn item(admin: &Admin, frame: &Frame, resource: &Resource) -> Item {
    Item {
        title: resource.title,
        page: resource.page,
        api: resource.api,
        icon: frame.resource_icon(admin.0.settings.icon(resource), resource.title),
        can_add: frame.allows(resource.access.create) && resource.unknown().is_none(),
    }
}

impl Item {
    pub(crate) fn add_page(&self) -> String {
        format!("{}/ajouter", self.page)
    }
}

pub(crate) fn is_light(headers: &HeaderMap) -> bool {
    read_preference(headers, THEME).is_some_and(|theme| theme == LIGHT)
}

impl<S: Send + Sync> FromRequestParts<S> for Shell
where
    Admin: FromRef<S>,
{
    type Rejection = Infallible;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let admin = Admin::from_ref(state);
        let Ok(frame) = Frame::from_request_parts(parts, state).await;
        // Un formulaire refusé n'a pas de page à rouvrir à son adresse.
        let here = if parts.method == axum::http::Method::GET {
            parts.uri.path_and_query().map(ToString::to_string)
        } else {
            None
        };
        Ok(Self {
            menu: menu(&admin, &frame),
            site: admin.0.title,
            is_light: is_light(&parts.headers),
            is_home: parts.uri.path() == PATH,
            here: here.unwrap_or_else(|| PATH.to_owned()),
            frame,
        })
    }
}
