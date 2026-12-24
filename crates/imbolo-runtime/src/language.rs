//! Langues d'un projet et traduction de ses messages.
//!
//! La phrase écrite dans le code sert de clé. Une phrase sans traduction reste affichée
//! telle quelle : aucun message ne disparaît.
//!
//! ```
//! use imbolo_runtime::language::Languages;
//!
//! let languages = Languages::new(&["fr", "en"])?.with("en", r#""{n} places libres" = "{n} free seats""#)?;
//! let english = languages.choose(None, Some("en-GB, fr;q=0.8"));
//! assert_eq!(english.translate("12 places libres"), "12 free seats");
//! assert_eq!(english.translate("autre phrase"), "autre phrase");
//! # Ok::<(), std::io::Error>(())
//! ```

mod catalog;

use std::borrow::Cow;
use std::sync::Arc;
use std::{fmt, io};

use axum::extract::{Request, State};
use axum::http::{HeaderMap, HeaderValue, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};

use crate::Error;
use crate::access::cookie;
use catalog::Catalog;

/// Cookie qui retient la langue choisie. Il ne contient rien de secret.
pub const COOKIE: &str = "langue";

/// Messages d'Imbolo déjà traduits.
const PROVIDED: [(&str, &str); 1] = [("en", include_str!("../traductions/en.toml"))];

const NAMES: [(&str, &str); 8] = [
    ("fr", "Français"),
    ("en", "English"),
    ("de", "Deutsch"),
    ("es", "Español"),
    ("it", "Italiano"),
    ("pt", "Português"),
    ("nl", "Nederlands"),
    ("ar", "العربية"),
];

/// Langue d'une demande, avec ses traductions.
#[derive(Clone)]
pub struct Language {
    code: &'static str,
    catalog: Arc<Catalog>,
}

/// Deux langues du même projet se distinguent par leur code.
impl PartialEq for Language {
    fn eq(&self, other: &Self) -> bool {
        self.code == other.code
    }
}

impl Eq for Language {}

impl fmt::Debug for Language {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_tuple("Language").field(&self.code).finish()
    }
}

impl Language {
    /// Code de la langue, comme `fr`.
    #[must_use]
    pub const fn code(&self) -> &'static str {
        self.code
    }

    /// Nom de la langue, écrit dans cette langue. Son code si Imbolo ne le connaît pas.
    #[must_use]
    pub fn name(&self) -> &'static str {
        let known = NAMES.iter().find(|(code, _)| *code == self.code);
        known.map_or(self.code, |(_, name)| name)
    }

    /// Traduit une phrase, ou la rend telle quelle.
    #[must_use]
    pub fn translate<'a>(&'a self, text: &'a str) -> Cow<'a, str> {
        self.catalog.translate(text)
    }

    fn error(&self, mut error: Error) -> Error {
        error.message = self.translate(&error.message).into_owned();
        for message in error.fields.values_mut() {
            *message = self.translate(message).into_owned();
        }
        error
    }
}

/// Langues déclarées par le projet. La première est celle par défaut.
#[derive(Debug, Clone)]
pub struct Languages(Vec<Language>);

impl Languages {
    /// Prépare les langues, avec les messages d'Imbolo déjà traduits.
    ///
    /// # Errors
    ///
    /// Renvoie une erreur si la liste est vide.
    pub fn new(codes: &[&'static str]) -> io::Result<Self> {
        if codes.is_empty() {
            return Err(io::Error::other("déclarer au moins une langue"));
        }
        let languages = codes.iter().map(|&code| Language {
            code,
            catalog: Arc::default(),
        });
        let languages = Self(languages.collect());
        let provided = PROVIDED.iter().filter(|(code, _)| codes.contains(code));
        let mut provided = provided.copied();
        provided.try_fold(languages, |languages, (code, text)| {
            languages.with(code, text)
        })
    }

    /// Ajoute les traductions d'un fichier. Elles remplacent celles déjà présentes.
    ///
    /// # Errors
    ///
    /// Renvoie une erreur si le fichier est incorrect ou si la langue n'est pas déclarée.
    pub fn with(mut self, code: &str, text: &str) -> io::Result<Self> {
        let mut languages = self.0.iter_mut();
        let language = languages.find(|language| language.code == code);
        let language =
            language.ok_or_else(|| io::Error::other(format!("langue non déclarée : {code}")))?;
        Arc::make_mut(&mut language.catalog)
            .add(text)
            .map_err(|error| io::Error::other(format!("traductions en langue {code} : {error}")))?;
        Ok(self)
    }

    /// Langues déclarées, dans l'ordre du projet.
    pub fn iter(&self) -> impl Iterator<Item = &Language> {
        self.0.iter()
    }

    /// Langue déclarée qui porte ce code.
    #[must_use]
    pub fn find(&self, code: &str) -> Option<&Language> {
        self.iter()
            .find(|language| language.code.eq_ignore_ascii_case(code))
    }

    /// Choisit d'après le cookie, puis le navigateur, puis le projet.
    ///
    /// Seule une langue déclarée peut être rendue : les textes reçus ne sont jamais repris.
    #[must_use]
    pub fn choose(&self, chosen: Option<&str>, accepted: Option<&str>) -> Language {
        let find = |code: &str| self.find(code);
        let found = chosen.and_then(find).or_else(|| {
            let ranked = ranked(accepted.unwrap_or_default());
            ranked.into_iter().find_map(|name| {
                // `en-GB` convient à `en`.
                let primary = name.split('-').next().unwrap_or_default();
                find(name).or_else(|| find(primary))
            })
        });
        found.unwrap_or(&self.0[0]).clone()
    }

    fn of(&self, headers: &HeaderMap) -> Language {
        let accepted = headers.get(header::ACCEPT_LANGUAGE);
        let accepted = accepted.and_then(|value| value.to_str().ok());
        self.choose(cookie::find(headers, COOKIE).as_deref(), accepted)
    }
}

/// Langues d'un en-tête `Accept-Language`, de la préférée à la moins souhaitée.
fn ranked(header: &str) -> Vec<&str> {
    let mut names: Vec<_> = header
        .split(',')
        .filter_map(|entry| {
            let (name, options) = entry.split_once(';').unwrap_or((entry, ""));
            let weight = options.trim().strip_prefix("q=");
            let weight: f32 = weight.map_or(Some(1.0), |weight| weight.parse().ok())?;
            (weight > 0.0).then_some((name.trim(), weight))
        })
        .collect();
    // Le tri est stable : à égalité, l'ordre écrit est gardé.
    names.sort_by(|(_, a), (_, b)| b.total_cmp(a));
    names.into_iter().map(|(name, _)| name).collect()
}

/// Attache la langue à la demande, avant tout refus.
pub(crate) async fn choose(
    State(languages): State<Languages>,
    mut request: Request,
    next: Next,
) -> Response {
    let language = languages.of(request.headers());
    request.extensions_mut().insert(language);
    // Les comptes proposent ces langues et y écrivent leurs messages.
    request.extensions_mut().insert(languages);
    next.run(request).await
}

/// Traduit une erreur à la sortie. Entre deux services, elle garde sa phrase d'origine.
pub(crate) async fn translate(request: Request, next: Next) -> Response {
    let language = request.extensions().get::<Language>().cloned();
    let mut response = next.run(request).await;
    let Some(language) = language else {
        return response;
    };
    let Some(error) = response.extensions_mut().remove::<Error>() else {
        return response;
    };
    let translated = language.error(error).into_response();
    let (mut parts, _) = response.into_parts();
    let (new, body) = translated.into_parts();
    // Les autres en-têtes restent, comme le délai avant un nouvel essai.
    parts.headers.remove(header::CONTENT_LENGTH);
    let code = HeaderValue::from_static(language.code);
    parts.headers.insert(header::CONTENT_LANGUAGE, code);
    let varies = HeaderValue::from_static("accept-language, cookie");
    parts.headers.append(header::VARY, varies);
    parts.extensions.extend(new.extensions);
    Response::from_parts(parts, body)
}

#[cfg(test)]
mod tests;
