//! Ce qui change dans l'application, dit par le code métier et noté par la règle d'accès.
//!
//! Le contrôle d'accès de chaque adresse connaît la personne et sait si l'action a réussi. Le
//! service, lui, sait quel élément a changé : il appelle [`note`]. Une action sans cet appel est
//! notée d'après son droit, comme `catalogue.produits.modifier`, sans nom ni champs.

use std::cell::RefCell;
use std::fmt::Display;

use axum::http::Method;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::access::Access;

/// Ce qui a été fait.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub enum Action {
    /// Un élément est créé.
    #[serde(rename = "ajout")]
    Addition,
    /// Un élément change.
    #[serde(rename = "modification")]
    Change,
    /// Un élément disparaît.
    #[serde(rename = "suppression")]
    Removal,
}

impl Action {
    const ALL: [Self; 3] = [Self::Addition, Self::Change, Self::Removal];

    /// Nom enregistré.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Addition => "ajout",
            Self::Change => "modification",
            Self::Removal => "suppression",
        }
    }

    /// Retrouve une action d'après son nom.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|action| action.name() == name)
    }
}

/// Action à enregistrer. L'auteur et le moment ne se choisissent pas.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Deed {
    /// Ce qui a été fait.
    pub action: Action,
    /// Nom de la ressource, comme `catalogue.produits`.
    pub resource: String,
    /// Identifiant de l'élément, vide s'il n'est pas connu.
    pub element: String,
    /// Nom de l'élément, vide s'il n'est pas connu.
    pub title: String,
    /// Noms des champs changés, sans leurs valeurs.
    pub fields: Vec<String>,
}

impl Deed {
    /// Décrit une création.
    #[must_use]
    pub fn added(resource: &str, element: impl Display, title: impl Display) -> Self {
        Self::new(Action::Addition, resource, element, title)
    }

    /// Décrit une modification, avec le nom des champs changés.
    ///
    /// Sans champ, rien n'a changé : [`note`] n'écrira rien.
    #[must_use]
    pub fn changed(
        resource: &str,
        element: impl Display,
        title: impl Display,
        fields: &[&str],
    ) -> Self {
        Self {
            fields: fields.iter().map(ToString::to_string).collect(),
            ..Self::new(Action::Change, resource, element, title)
        }
    }

    /// Décrit une suppression.
    #[must_use]
    pub fn removed(resource: &str, element: impl Display, title: impl Display) -> Self {
        Self::new(Action::Removal, resource, element, title)
    }

    fn new(action: Action, resource: &str, element: impl Display, title: impl Display) -> Self {
        Self {
            action,
            resource: resource.to_owned(),
            element: element.to_string(),
            title: title.to_string(),
            fields: Vec::new(),
        }
    }
}

/// Garde le nom des champs dont la valeur a changé.
#[must_use]
pub fn differences<const N: usize>(fields: [(&'static str, bool); N]) -> Vec<&'static str> {
    let changed = fields.into_iter().filter(|(_, is_changed)| *is_changed);
    changed.map(|(name, _)| name).collect()
}

/// Ce que le code métier a dit pendant une demande.
#[derive(Default)]
struct Notes {
    /// `None` tant que [`note`] n'a pas été appelée.
    deeds: Option<Vec<Deed>>,
    /// Fichier joint remplacé ou retiré.
    file: Option<String>,
}

tokio::task_local! {
    static NOTES: RefCell<Notes>;
}

/// Annonce une action. Elle est écrite si la demande réussit, avec la personne connectée.
///
/// Sans personne connectée, par exemple dans une tâche ou un événement, l'appel n'a aucun effet.
///
/// ```
/// use imbolo_runtime::journal::{Deed, note};
///
/// note(Deed::changed("catalogue.produits", 4, "Chaise", &["prix"]));
/// ```
pub fn note(deed: Deed) {
    let _ = NOTES.try_with(|notes| {
        let mut notes = notes.borrow_mut();
        let deeds = notes.deeds.get_or_insert_default();
        if deed.action != Action::Change || !deed.fields.is_empty() {
            deeds.push(deed);
        }
    });
}

/// Annonce le fichier joint qui vient de changer.
pub(crate) fn note_file(name: &str) {
    let _ = NOTES.try_with(|notes| notes.borrow_mut().file = Some(name.to_owned()));
}

/// Exécute une demande et rend les actions annoncées, ou celle que sa règle laisse deviner.
pub(crate) async fn watch<T>(
    request: impl Future<Output = T>,
    implied: Option<Deed>,
) -> (T, Vec<Deed>) {
    let watched = async {
        let answer = request.await;
        (answer, NOTES.with(RefCell::take))
    };
    let (answer, notes) = NOTES.scope(RefCell::default(), watched).await;
    let implied = implied.map(|deed| Deed {
        fields: notes.file.into_iter().collect(),
        ..deed
    });
    let deeds = notes.deeds.unwrap_or_else(|| implied.into_iter().collect());
    (answer, deeds)
}

/// Action que désigne un droit, comme `catalogue.produits.ajouter`. Une lecture n'en donne pas.
pub(crate) fn implied(access: Access, method: &Method, element: &str) -> Option<Deed> {
    let Access::Permission(permission) = access else {
        return None;
    };
    let (resource, right) = permission.rsplit_once('.')?;
    let action = match right {
        "voir" => return None,
        "ajouter" => Action::Addition,
        "supprimer" => Action::Removal,
        _ => Action::Change,
    };
    // `administration.ouvrir` ouvre un lieu : il ne désigne aucune ressource.
    let is_resource = resource.contains('.') && !method.is_safe();
    is_resource.then(|| Deed::new(action, resource, element, ""))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    #[test]
    fn un_droit_designe_une_action() {
        let deed = |right: &'static str, method: Method| {
            let deed = implied(Access::Permission(right), &method, "3");
            deed.map(|deed| (deed.action, deed.resource, deed.element))
        };
        let expected = |action| Some((action, "ventes.clients".to_owned(), "3".to_owned()));
        for (right, action) in [
            ("ventes.clients.ajouter", Action::Addition),
            ("ventes.clients.modifier", Action::Change),
            ("ventes.clients.relancer", Action::Change),
            ("ventes.clients.supprimer", Action::Removal),
        ] {
            assert_eq!(deed(right, Method::POST), expected(action), "{right}");
            assert_eq!(deed(right, Method::GET), None, "{right}");
        }
        assert_eq!(deed("ventes.clients.voir", Method::POST), None);
        assert_eq!(deed("administration.ouvrir", Method::POST), None);
        assert_eq!(implied(Access::Authenticated, &Method::POST, "3"), None);
    }

    #[tokio::test]
    async fn le_code_metier_precise_ce_que_le_droit_laisse_deviner() {
        let guess = || implied(Access::Permission("a.b.modifier"), &Method::PUT, "1");
        // Hors d'une demande, l'appel n'a aucun effet.
        note(Deed::added("a.b", 1, "Un"));

        let (_, deeds) = watch(async {}, guess()).await;
        assert_eq!(deeds, [guess().unwrap()]);

        let (_, deeds) = watch(async { note_file("photo") }, guess()).await;
        assert_eq!(deeds[0].fields, ["photo"]);

        let precise = Deed::changed("a.b", 1, "Un", &differences([("nom", true), ("x", false)]));
        let (_, deeds) = watch(async { note(precise.clone()) }, guess()).await;
        assert_eq!(precise.fields, ["nom"]);
        assert_eq!(deeds, [precise]);

        // Enregistrer sans rien changer n'apprend rien à personne.
        let unchanged = async { note(Deed::changed("a.b", 1, "Un", &[])) };
        assert!(watch(unchanged, guess()).await.1.is_empty());
    }
}
