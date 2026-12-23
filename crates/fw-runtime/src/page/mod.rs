//! Pages rendues par le serveur, utilisables sans JavaScript.
//!
//! ```
//! use fw_runtime::access::{Access, Routes};
//! use fw_runtime::page::Page;
//!
//! let routes: Routes = Routes::new().page("/", Access::Public, async || Page("<h1>Accueil</h1>"));
//! // Une page n'est pas une URL de l'API.
//! assert!(routes.operations().is_empty());
//! ```

pub mod client;
mod errors;
mod site;
mod total;

use std::fmt::{Display, Write as _};

use axum::extract::{FromRequestParts, OriginalUri};
use axum::http::request::Parts;
use axum::http::{HeaderName, HeaderValue, header};
use axum::response::{Html, IntoResponse, Redirect, Response};

use crate::access::{Access, Guard, Identity};
use crate::input::FormState;
use crate::time::Zone;
use crate::{Error, ErrorKind, Result};

pub(crate) use errors::present;
pub use errors::{ErrorView, Pages};
pub use site::{Count, Entry, Overview, Site};
pub use total::Total;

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
    path: String,
    notice: String,
}

impl Frame {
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

    /// Indique si la personne passerait cette règle. Sert à montrer ou non une action.
    #[must_use]
    pub fn allows(&self, access: Access) -> bool {
        match access {
            Access::Public => true,
            Access::Authenticated => self.is_signed_in(),
            Access::Role(role) => self.has_role(role),
        }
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
            zone: parts.extensions.get::<Zone>().cloned().unwrap_or_default(),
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
/// use fw_runtime::page::local;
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
