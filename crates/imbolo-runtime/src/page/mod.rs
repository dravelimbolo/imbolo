//! Pages rendues par le serveur, utilisables sans JavaScript.
//!
//! ```
//! use imbolo_runtime::access::{Access, Routes};
//! use imbolo_runtime::page::Page;
//!
//! let routes: Routes = Routes::new().page("/", Access::Public, async || Page("<h1>Accueil</h1>"));
//! // Une page n'est pas une URL de l'API.
//! assert!(routes.operations().is_empty());
//! ```

pub mod client;
mod errors;
mod list;
mod presentation;
mod shown;
mod site;
mod span;
mod total;
mod visit;

use std::fmt::{Display, Write as _};

use axum::extract::{FromRequestParts, OriginalUri};
use axum::http::request::Parts;
use axum::http::{HeaderName, HeaderValue, header};
use axum::response::{Html, IntoResponse, Redirect, Response};

use crate::access::{Access, Guard, Identity};
use crate::file::FileInfo;
use crate::input::FormState;
use crate::language::Language;
use crate::time::Zone;
use crate::{Error, ErrorKind, Result};

pub(crate) use errors::present;
pub use errors::{ErrorView, Pages};
pub use imbolo_icons::{ICONS, icon};
pub use list::List;
pub use shown::Shown;
pub use site::{Count, Entry, Overview, Site};
pub use span::{Span, Step};
pub use total::Total;
pub use visit::{Answer, Sent, Visit};

/// Une page peut montrer des données personnelles : aucun cache ne la garde.
pub const NO_STORE: [(HeaderName, HeaderValue); 1] =
    [(header::CACHE_CONTROL, HeaderValue::from_static("no-store"))];

/// Page HTML, en général un gabarit Askama.
#[derive(Debug, Clone, Copy)]
pub struct Page<T>(pub T);

impl<T: Display> IntoResponse for Page<T> {
    fn into_response(self) -> Response {
        let mut text = String::new();
        if write!(text, "{}", self.0).is_err() {
            tracing::error!("gabarit impossible à rendre");
            return Error::new(ErrorKind::Internal, "erreur interne").into_response();
        }
        (NO_STORE, Html(text)).into_response()
    }
}

/// Ce que le gabarit commun doit savoir : la personne, la page ouverte et l'action terminée.
///
/// Convient aux pages ouvertes à tous : sans session, `visitor` vaut `None`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Frame {
    /// Personne connectée.
    pub visitor: Option<Identity>,
    /// Fuseau des heures affichées.
    pub zone: Zone,
    /// Langue de la page. `None` si le projet n'en déclare pas.
    pub language: Option<Language>,
    path: String,
    notice: String,
}

impl Frame {
    /// Contexte d'une page d'erreur : une panne peut empêcher de savoir qui est connecté.
    #[must_use]
    pub fn of_error(error: &ErrorView) -> Self {
        Self {
            language: error.language.clone(),
            ..Self::default()
        }
    }

    /// Code de la langue, pour l'attribut `lang`.
    #[must_use]
    pub fn lang(&self) -> &'static str {
        self.language.as_ref().map_or("fr", Language::code)
    }

    /// Texte écrit dans la page, traduit. Ne jamais lui donner une donnée enregistrée.
    #[must_use]
    pub fn t(&self, text: impl Display) -> String {
        let text = text.to_string();
        match &self.language {
            Some(language) => language.translate(&text).into_owned(),
            None => text,
        }
    }

    /// Nom accordé avec un nombre, puis traduit.
    #[must_use]
    pub fn count(&self, number: &u64, one: &str, several: &str) -> String {
        // Zéro est au singulier en français et au pluriel en anglais.
        let is_one = *number == 1 || *number == 0 && matches!(self.lang(), "fr" | "pt-BR");
        self.t(if is_one { one } else { several })
    }

    /// Valeur telle qu'une personne la lit : date, oui ou non, valeur absente.
    #[must_use]
    pub fn shown(&self, value: impl Shown) -> String {
        value.shown(self)
    }

    /// Valeur d'un choix, telle qu'une personne la lit : `en_attente` devient « En attente ».
    ///
    /// Le résultat se traduit comme une phrase du projet.
    #[must_use]
    pub fn choice(&self, value: impl Shown) -> String {
        let text = value.shown(self).replace('_', " ");
        let mut letters = text.chars();
        let first = letters.next().into_iter().flat_map(char::to_uppercase);
        self.t(first.chain(letters).collect::<String>())
    }

    /// Nom d'un fichier joint, ou son absence.
    #[must_use]
    pub fn file(&self, file: &Option<FileInfo>) -> String {
        let file = file.as_ref();
        file.map_or_else(|| self.t("Aucun fichier"), |file| file.name.clone())
    }

    /// Dessin d'une ressource : celui du projet, sinon celui qui convient à son titre.
    #[must_use]
    pub fn resource_icon<'a>(&self, chosen: &'a str, title: &str) -> &'a str {
        if chosen.is_empty() {
            imbolo_icons::icon_or_default(title)
        } else {
            chosen
        }
    }

    /// Dessin d'un élément d'après son nom, sinon celui de sa ressource.
    #[must_use]
    pub fn item_icon<'a>(&self, name: impl Display, otherwise: &'a str) -> &'a str {
        icon(&name.to_string()).unwrap_or(otherwise)
    }

    /// Adresse d'une image jointe, ou un texte vide si le fichier manque ou n'est pas une image.
    #[must_use]
    pub fn image(&self, file: &Option<FileInfo>, address: impl Display) -> String {
        let image = file.as_ref().filter(|file| file.is_image());
        image.map_or_else(String::new, |_| address.to_string())
    }

    /// Indique si la personne est connectée.
    #[must_use]
    pub fn is_signed_in(&self) -> bool {
        self.visitor.is_some()
    }

    /// Indique si la personne a ce rôle. Sert à l'affichage, jamais à protéger une URL.
    #[must_use]
    pub fn has_role(&self, role: &str) -> bool {
        let visitor = self.visitor.as_ref();
        visitor.is_some_and(|identity| identity.has_role(role))
    }

    /// Indique si la personne a ce droit. Sert à l'affichage, jamais à protéger une URL.
    #[must_use]
    pub fn can(&self, permission: &str) -> bool {
        let visitor = self.visitor.as_ref();
        visitor.is_some_and(|identity| identity.can(permission))
    }

    /// Indique si la personne passerait cette règle. Sert à montrer ou non une action.
    #[must_use]
    pub fn allows(&self, access: Access) -> bool {
        let visitor = self.visitor.as_ref();
        access == Access::Public || visitor.is_some_and(|identity| identity.passes(access))
    }

    /// Indique si la page ouverte est `path` ou l'une de ses pages.
    #[must_use]
    pub fn is_current(&self, path: &str) -> bool {
        let rest = self.path.strip_prefix(path);
        rest.is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
    }

    /// Mot placé dans l'adresse par [`done`], vide sinon.
    ///
    /// N'importe qui peut l'écrire : le comparer aux mots connus, sans l'afficher.
    #[must_use]
    pub fn notice(&self) -> &str {
        &self.notice
    }
}

/// Réaffiche un formulaire refusé, avec sa saisie et la raison du refus.
///
/// # Errors
///
/// Rend l'erreur si la personne ne peut pas la corriger : une page d'erreur convient mieux.
pub fn again<T: Display>(
    form: FormState,
    error: Error,
    page: impl FnOnce(FormState) -> T,
) -> Result<Response> {
    let status = error.kind.status();
    match error.kind {
        ErrorKind::Invalid
        | ErrorKind::Conflict
        | ErrorKind::Unauthenticated
        | ErrorKind::TooManyRequests => {
            Ok((status, Page(page(form.refused(error)))).into_response())
        }
        ErrorKind::NotFound
        | ErrorKind::Forbidden
        | ErrorKind::TooLarge
        | ErrorKind::Internal
        | ErrorKind::Unavailable => Err(error),
    }
}

/// Paramètre qui annonce l'action terminée.
const NOTICE: &str = "avis";

impl<S: Sync> FromRequestParts<S> for Frame {
    type Rejection = std::convert::Infallible;

    async fn from_request_parts(
        parts: &mut Parts,
        _: &S,
    ) -> std::result::Result<Self, Self::Rejection> {
        let visitor = match parts.extensions.get::<Identity>() {
            Some(identity) => Some(identity.clone()),
            None => {
                let guard = parts.extensions.get::<Guard>().cloned();
                let guard = guard.unwrap_or_default();
                guard.identify(&parts.headers).await.ok()
            }
        };
        // Un module ne voit que la fin de l'adresse, sans son préfixe.
        let uri = parts.extensions.get::<OriginalUri>();
        let uri = uri.map_or(&parts.uri, |OriginalUri(uri)| uri);
        let query = uri.query().unwrap_or_default();
        let pairs: Vec<(String, String)> = serde_urlencoded::from_str(query).unwrap_or_default();
        let notice = pairs.into_iter().find(|(name, _)| name == NOTICE);
        Ok(Self {
            visitor,
            language: parts.extensions.get::<Language>().cloned(),
            zone: Zone::of(&parts.headers, &parts.extensions),
            path: uri.path().to_owned(),
            notice: notice.map(|(_, value)| value).unwrap_or_default(),
        })
    }
}

/// Envoie vers une page qui confirme l'action, par exemple `cree` ou `supprime`.
///
/// # Errors
///
/// Renvoie une erreur si l'adresse sort de l'application.
pub fn done(path: &str, notice: &str) -> Result<Redirect> {
    let separator = if path.contains('?') { '&' } else { '?' };
    go_to(&format!("{path}{separator}{NOTICE}={notice}"))
}

/// Envoie le navigateur vers une autre page, après une écriture réussie.
///
/// Actualiser la page d'arrivée ne renvoie pas le formulaire.
///
/// # Errors
///
/// Renvoie une erreur si l'adresse sort de l'application.
pub fn go_to(path: &str) -> Result<Redirect> {
    local(path)
        .map(Redirect::to)
        .ok_or_else(|| Error::new(ErrorKind::Invalid, "adresse de retour refusée"))
}

/// Rend le chemin s'il reste dans l'application.
///
/// Les navigateurs lisent `//site` et `/\site` comme l'adresse d'un autre site, et
/// ignorent les tabulations et les retours à la ligne.
///
/// ```
/// use imbolo_runtime::page::local;
///
/// assert_eq!(local("/catalogue?page=2"), Some("/catalogue?page=2"));
/// assert_eq!(local("//mechant.fr"), None);
/// ```
#[must_use]
pub fn local(path: &str) -> Option<&str> {
    let is_local = path.starts_with('/')
        && !path.starts_with("//")
        && !path.contains('\\')
        && path.chars().all(|c| c.is_ascii_graphic());
    is_local.then_some(path)
}

#[cfg(test)]
mod tests;
