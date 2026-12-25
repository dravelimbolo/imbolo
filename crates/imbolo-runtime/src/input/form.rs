//! Formulaire d'une page, réaffiché avec sa saisie et ses erreurs.

use std::collections::{BTreeMap, BTreeSet};

use axum::body::Bytes;
use axum::extract::{FromRequest, Request};
use axum::response::{IntoResponse, Response};
use serde::de::DeserializeOwned;
use serde_json::Value;

use super::fields::{self, Source};
use super::pairs;
use crate::{Error, Result};

/// Sépare les identifiants des cases cochées, envoyés sous le même nom.
pub(super) const SEPARATOR: char = ',';

/// Réunit les identifiants envoyés sous le même nom. Pour tout autre texte répété, le dernier l'emporte.
pub(super) fn joined(
    pairs: impl IntoIterator<Item = (String, String)>,
) -> BTreeMap<String, String> {
    let mut values: BTreeMap<String, String> = BTreeMap::new();
    // Retenir les listes évite de relire tout ce qui est réuni à chaque nouvelle case.
    let mut lists = BTreeSet::new();
    let is_list = |text: &str| {
        text.split(SEPARATOR)
            .all(|part| part.parse::<i64>().is_ok())
    };
    for (name, value) in pairs {
        let is_number = is_list(&value);
        match values.get_mut(&name) {
            Some(known) if is_number && lists.contains(&name) => {
                known.push(SEPARATOR);
                known.push_str(&value);
            }
            _ => {
                if is_number {
                    lists.insert(name.clone());
                } else {
                    lists.remove(&name);
                }
                values.insert(name, value);
            }
        }
    }
    values
}

/// Saisie d'un formulaire et ses erreurs, à donner au gabarit.
///
/// Une valeur peut être un mot de passe : ce type n'est pas affichable, et un champ
/// secret ne doit jamais être réaffiché.
#[derive(Clone, Default)]
pub struct FormState {
    values: BTreeMap<String, String>,
    error: Option<Error>,
}

impl FormState {
    /// Formulaire déjà rempli, pour une modification.
    pub fn filled<N: Into<String>, V: Into<String>>(
        values: impl IntoIterator<Item = (N, V)>,
    ) -> Self {
        let values = values.into_iter();
        Self {
            values: joined(values.map(|(name, value)| (name.into(), value.into()))),
            error: None,
        }
    }

    /// Même saisie, avec la raison du refus.
    #[must_use]
    pub fn refused(mut self, error: Error) -> Self {
        self.error = Some(error);
        self
    }

    /// Texte saisi, vide si le champ est absent.
    #[must_use]
    pub fn value(&self, name: &str) -> &str {
        self.values.get(name).map_or("", String::as_str)
    }

    /// Indique si une case est cochée.
    #[must_use]
    pub fn is_checked(&self, name: &str) -> bool {
        matches!(self.value(name), "on" | "true")
    }

    /// Vrai si cette valeur est celle choisie dans une liste.
    #[must_use]
    pub fn is_chosen(&self, name: &str, value: impl AsRef<str>) -> bool {
        self.value(name) == value.as_ref()
    }

    /// Identifiants cochés dans une liste de cases, ou choisi dans une liste.
    #[must_use]
    pub fn ids(&self, name: &str) -> Vec<i64> {
        let parts = self.value(name).split(SEPARATOR);
        parts.filter_map(|part| part.trim().parse().ok()).collect()
    }

    /// Erreur d'un champ, vide si la valeur est correcte.
    #[must_use]
    pub fn error(&self, name: &str) -> &str {
        let error = self.error.as_ref().and_then(|error| error.fields.get(name));
        error.map_or("", String::as_str)
    }

    /// Explication générale du refus, vide si le formulaire est accepté.
    #[must_use]
    pub fn message(&self) -> &str {
        self.error
            .as_ref()
            .map_or("", |error| error.message.as_str())
    }
}

/// Formulaire envoyé par une page. Un contenu refusé reste disponible pour être corrigé.
#[derive(Clone)]
pub struct Form<T> {
    /// Saisie, telle que la personne l'a écrite.
    pub state: FormState,
    /// Valeurs lues, ou les erreurs de tous les champs.
    pub content: Result<T>,
}

impl<T: DeserializeOwned, S: Send + Sync> FromRequest<S> for Form<T> {
    type Rejection = Response;

    async fn from_request(request: Request, state: &S) -> std::result::Result<Self, Response> {
        let source = super::source(request.headers(), request.extensions());
        let source = source.map_err(IntoResponse::into_response)?;
        if source == Source::Json {
            return Err(super::invalid("envoyer un formulaire").into_response());
        }
        let bytes = Bytes::from_request(request, state).await;
        let bytes = bytes.map_err(IntoResponse::into_response)?;
        let values = joined(pairs(&bytes).map_err(IntoResponse::into_response)?);
        let object = values.iter();
        let object = object.map(|(name, text)| (name.clone(), Value::String(text.clone())));
        let content = fields::read(object.collect(), &source);
        let error = content.as_ref().err().cloned();
        Ok(Self {
            state: FormState { values, error },
            content,
        })
    }
}
