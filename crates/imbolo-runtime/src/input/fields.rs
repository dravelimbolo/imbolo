//! Conversion d'un objet vers un type, champ par champ.

use std::collections::BTreeMap;

use serde::de::DeserializeOwned;
use serde_json::{Map, Value, json};

use super::form::SEPARATOR;
use super::invalid;
use crate::decimal;
use crate::time::{self, Zone};
use crate::{Error, Result};

/// Nombre de champs examinés avant d'abandonner.
const MAXIMUM_FIELDS: usize = 100;

#[derive(Clone, PartialEq, Eq)]
pub(super) enum Source {
    Json,
    /// Toutes les valeurs sont du texte et une case décochée est absente. Une heure y est
    /// écrite sans fuseau : c'est celui des pages.
    Form(Zone),
}

enum Problem {
    Missing(String),
    Unknown(String),
    WrongType(String, Option<&'static str>),
}

/// Convertit l'objet.
///
/// serde s'arrête à la première erreur. Une valeur provisoire permet de poursuivre
/// jusqu'à la suivante. Si une erreur est trouvée, le résultat n'est jamais rendu.
pub(super) fn read<T: DeserializeOwned>(
    mut object: Map<String, Value>,
    source: &Source,
) -> Result<T> {
    let zone = match source {
        Source::Json => None,
        Source::Form(zone) => Some(zone),
    };
    refuse_null(&object)?;
    let mut errors = BTreeMap::new();
    for _ in 0..=MAXIMUM_FIELDS {
        let problem = match convert::<T>(&object) {
            Ok(value) if errors.is_empty() => {
                return Ok(if zone.is_some() {
                    without_blanks(object, value)
                } else {
                    value
                });
            }
            Ok(_) => break,
            Err(problem) => problem.ok_or_else(|| invalid("contenu incorrect"))?,
        };
        let (name, message) = match problem {
            Problem::Unknown(name) => {
                object.remove(&name);
                errors.insert(name, "champ inconnu");
                continue;
            }
            Problem::Missing(name) => (name, "est obligatoire"),
            Problem::WrongType(name, _) if zone.is_some() && is_blank(&object, &name) => {
                (name, "est obligatoire")
            }
            Problem::WrongType(name, reason) => (name, reason.unwrap_or("valeur incorrecte")),
        };
        let mut message = message;
        if let Some(zone) = zone {
            let mut readings = from_text(object.get(&name));
            match local_time(object.get(&name), zone) {
                Some(Ok(moment)) => readings.push(moment),
                Some(Err(reason)) if time::explanation(message).is_some() => message = reason,
                _ => {}
            }
            if replace::<T>(&mut object, &name, &readings) {
                continue;
            }
        }
        errors.insert(name.clone(), message);
        let placeholders = [
            json!(null),
            json!(0),
            json!(false),
            json!(""),
            json!([]),
            json!({}),
            json!("2000-01-01"),
            json!("2000-01-01T00:00:00Z"),
            json!("00:00"),
            json!("0"),
        ];
        if !replace::<T>(&mut object, &name, &placeholders) {
            break;
        }
    }
    Err(Error::invalid_fields(errors))
}

/// PostgreSQL refuse ce caractère, qu'aucune personne ne saisit.
fn refuse_null(object: &Map<String, Value>) -> Result<()> {
    let refused = object.iter().filter(|(_, value)| contains_null(value));
    let mut errors = refused
        .map(|(name, _)| (name.as_str(), "caractère interdit"))
        .peekable();
    if errors.peek().is_none() {
        return Ok(());
    }
    Err(Error::invalid_fields(errors))
}

fn contains_null(value: &Value) -> bool {
    match value {
        Value::String(text) => text.contains('\0'),
        Value::Array(values) => values.iter().any(contains_null),
        Value::Object(object) => object
            .iter()
            .any(|(name, value)| name.contains('\0') || contains_null(value)),
        _ => false,
    }
}

/// Reconnaît, parmi les erreurs de lecture, celles qu'une personne peut comprendre.
fn explanation(error: &str) -> Option<&'static str> {
    time::explanation(error).or_else(|| decimal::explanation(error))
}

fn is_blank(object: &Map<String, Value>, name: &str) -> bool {
    let text = object.get(name).and_then(Value::as_str);
    text.is_some_and(|text| text.trim().is_empty())
}

/// Un texte facultatif laissé vide est absent. `value` est rendu si rien ne change.
///
/// Les champs vides sont essayés ensemble. Un groupe refusé est coupé en deux : des milliers de
/// champs inconnus ne demandent ainsi que quelques lectures.
fn without_blanks<T: DeserializeOwned>(mut object: Map<String, Value>, mut value: T) -> T {
    let names = object.keys().filter(|name| is_blank(&object, name));
    let mut groups = vec![names.cloned().collect::<Vec<_>>()];
    while let Some(mut names) = groups.pop() {
        if names.is_empty() {
            continue;
        }
        let texts: Vec<_> = names
            .iter()
            .map(|name| object.insert(name.clone(), Value::Null).unwrap_or_default())
            .collect();
        if let Ok(read) = convert::<T>(&object) {
            value = read;
            continue;
        }
        for (name, text) in names.iter().zip(texts) {
            object.insert(name.clone(), text);
        }
        if names.len() > 1 {
            groups.push(names.split_off(names.len() / 2));
            groups.push(names);
        }
    }
    value
}

/// Interprétations possibles d'une valeur de formulaire.
fn from_text(value: Option<&Value>) -> Vec<Value> {
    match value.and_then(Value::as_str).map(str::trim) {
        // Une case décochée n'est pas envoyée, ni une liste de cases sans aucune cochée.
        None => vec![json!(false), json!([])],
        Some("") => vec![Value::Null],
        Some("on") => vec![json!(true)],
        // Seuls un nombre ou un booléen sont repris : jamais un objet caché dans un texte.
        Some(text) => {
            let single = serde_json::from_str(text).into_iter();
            let single = single.filter(|value: &Value| value.is_number() || value.is_boolean());
            single.chain(numbers(text)).collect()
        }
    }
}

/// Cases cochées d'une même liste, réunies par le formulaire.
fn numbers(text: &str) -> Option<Value> {
    let numbers = text.split(SEPARATOR).map(str::parse::<i64>);
    let numbers = numbers.collect::<std::result::Result<Vec<_>, _>>();
    numbers.ok().map(|numbers| json!(numbers))
}

/// Heure saisie sans fuseau, avec le fuseau des pages.
fn local_time(
    value: Option<&Value>,
    zone: &Zone,
) -> Option<std::result::Result<Value, &'static str>> {
    let found = zone.read(value?.as_str()?.trim())?;
    Some(found.map(|moment| json!(moment)))
}

/// Garde la première valeur acceptée pour ce champ.
fn replace<T: DeserializeOwned>(
    object: &mut Map<String, Value>,
    name: &str,
    values: &[Value],
) -> bool {
    for value in values {
        object.insert(name.to_owned(), value.clone());
        let is_refused = match convert::<T>(object) {
            Err(Some(Problem::WrongType(refused, _) | Problem::Missing(refused))) => {
                refused == name
            }
            Err(None) => true,
            Ok(_) | Err(Some(Problem::Unknown(_))) => false,
        };
        if !is_refused {
            return true;
        }
    }
    false
}

/// `None` désigne une erreur qui ne vise aucun champ.
fn convert<T: DeserializeOwned>(
    object: &Map<String, Value>,
) -> std::result::Result<T, Option<Problem>> {
    serde_path_to_error::deserialize(object).map_err(|error| {
        let message = error.inner().to_string();
        let quoted = || message.split('`').nth(1).map(ToOwned::to_owned);
        if message.starts_with("missing field") {
            return quoted().map(Problem::Missing);
        }
        if message.starts_with("unknown field") {
            return quoted().map(Problem::Unknown);
        }
        let path = error.path().to_string();
        let name = path.split(['.', '[']).next().unwrap_or_default();
        object
            .contains_key(name)
            .then(|| Problem::WrongType(name.to_owned(), explanation(&message)))
    })
}
