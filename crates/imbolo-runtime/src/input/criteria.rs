//! Critères d'une liste, écrits après `?`.

use axum::extract::FromRequestParts;
use axum::http::request::Parts;
use serde::de::DeserializeOwned;
use serde_json::Value;

use super::fields::{self, Source};
use super::{FormState, pairs};
use crate::time::Zone;
use crate::{Error, Result};

/// Paramètres d'une liste. Un champ laissé vide par un formulaire est absent.
#[derive(Clone)]
pub struct Criteria<T> {
    /// Texte de chaque critère, pour remplir le formulaire de recherche.
    pub state: FormState,
    /// Valeurs lues, ou les erreurs de tous les paramètres.
    pub content: Result<T>,
}

impl<T: DeserializeOwned, S: Send + Sync> FromRequestParts<S> for Criteria<T> {
    type Rejection = Error;

    async fn from_request_parts(parts: &mut Parts, _: &S) -> Result<Self> {
        let query = parts.uri.query().unwrap_or_default();
        let pairs = pairs(query.as_bytes()).map_err(|_| super::invalid("paramètres incorrects"))?;
        let filled = pairs.into_iter();
        let filled: Vec<_> = filled.filter(|(_, text)| !text.trim().is_empty()).collect();
        let object = filled.iter();
        let object = object.map(|(name, text)| (name.clone(), Value::String(text.clone())));
        let source = Source::Form(Zone::of(&parts.headers, &parts.extensions));
        let content = fields::read(object.collect(), &source);
        let state = FormState::filled(filled);
        Ok(Self { state, content })
    }
}

/// Ordre demandé pour une liste.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Order<C> {
    /// Colonne.
    pub column: C,
    /// Vrai du plus grand au plus petit.
    pub is_descending: bool,
}

impl<C: Copy> Order<C> {
    /// Lit `prix`, ou `-prix` pour l'ordre inverse, parmi les colonnes connues.
    ///
    /// # Errors
    ///
    /// Renvoie une erreur sur le champ `sort` si la colonne n'est pas dans `columns`.
    ///
    /// ```
    /// use imbolo_runtime::input::Order;
    ///
    /// let columns = [("prix", 1)];
    /// let order = Order::read("-prix", &columns)?.unwrap();
    /// assert!(order.column == 1 && order.is_descending);
    /// assert_eq!(Order::read("", &columns)?, None);
    /// assert!(Order::read("secret", &columns).unwrap_err().fields.contains_key("sort"));
    /// # Ok::<(), imbolo_runtime::Error>(())
    /// ```
    pub fn read(text: &str, columns: &[(&str, C)]) -> Result<Option<Self>> {
        if text.is_empty() {
            return Ok(None);
        }
        let (name, is_descending) = match text.strip_prefix('-') {
            Some(name) => (name, true),
            None => (text, false),
        };
        let found = columns.iter().find(|(known, _)| *known == name);
        let unknown = || Error::invalid_fields([("sort", "ordre inconnu")]);
        let (_, column) = found.ok_or_else(unknown)?;
        Ok(Some(Self {
            column: *column,
            is_descending,
        }))
    }
}
