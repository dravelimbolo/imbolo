//! Noms des types publiés.
//!
//! Chaque type porte d'abord le chemin de ses routes, comme `catalogue.produits.Produit`. Le nom
//! publié est le plus court possible et ne dépend ni de l'ordre des modules ni des processus :
//! un client déjà généré reste valable après une extraction.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Map, Value, json};

const REFERENCE: &str = "#/components/schemas/";

pub(super) type Schemas = Map<String, Value>;
type Renames = BTreeMap<String, String>;

pub(super) fn reference(name: &str) -> Value {
    json!({ "$ref": format!("{REFERENCE}{name}") })
}

/// Un texte ou un nombre s'écrit sur place. Un type nommé `String` masquerait celui du langage client.
pub(super) fn is_simple(schema: &Value) -> bool {
    let kind = schema["type"].as_str();
    let is_simple = matches!(kind, Some("string" | "integer" | "number" | "boolean"));
    is_simple && schema.get("enum").is_none()
}

/// Nouveaux noms des types de routes placées sous un préfixe.
pub(super) fn placed_under(prefix: &str, known: &Schemas, added: &Schemas) -> Renames {
    let prefix = prefix.trim_matches('/');
    let prefix = prefix.replace(|letter: char| !letter.is_ascii_alphanumeric(), "_");
    let place = |name: &String| {
        if prefix.is_empty() {
            name.clone()
        } else {
            format!("{prefix}.{name}")
        }
    };
    let mut renames = Renames::new();
    for (name, schema) in added {
        let placed = place(name);
        let is_taken = known
            .get(&placed)
            .is_some_and(|existing| existing != schema);
        let mut candidates = (2..).map(|number| format!("{placed}{number}"));
        let is_free = |name: &String| !known.contains_key(name) && !added.contains_key(name);
        let new = if is_taken {
            candidates.find(is_free).unwrap_or(placed)
        } else {
            placed
        };
        renames.insert(name.clone(), new);
    }
    renames
}

/// Change le nom des types cités, à toute profondeur.
pub(super) fn rename(value: &mut Value, renames: &Renames) {
    match value {
        Value::String(text) => {
            let name = text.strip_prefix(REFERENCE);
            if let Some(new) = name.and_then(|name| renames.get(name)) {
                *text = format!("{REFERENCE}{new}");
            }
        }
        Value::Array(items) => items.iter_mut().for_each(|item| rename(item, renames)),
        Value::Object(fields) => fields.values_mut().for_each(|field| rename(field, renames)),
        _ => {}
    }
}

pub(super) fn merge(known: &mut Schemas, added: Schemas, renames: &Renames) {
    for (name, mut schema) in added {
        rename(&mut schema, renames);
        let name = renames.get(&name).cloned().unwrap_or(name);
        known.insert(name, schema);
    }
}

/// Réunit le document d'un service avec celui de l'application.
#[cfg_attr(not(feature = "remote"), allow(dead_code))]
pub(super) fn unite(document: &mut Value, mut service: Value) {
    let added = take(&mut service, "/components/schemas");
    if let Some(Value::Object(known)) = document.pointer_mut("/components/schemas") {
        known.extend(added);
    }
    if let (Some(known), Some(added)) = (
        document["tags"].as_array_mut(),
        service["tags"].as_array_mut(),
    ) {
        known.append(added);
    }
    for (path, methods) in take(&mut service, "/paths") {
        document["paths"][path] = methods;
    }
}

fn take(value: &mut Value, pointer: &str) -> Schemas {
    match value.pointer_mut(pointer).map(Value::take) {
        Some(Value::Object(object)) => object,
        _ => Map::new(),
    }
}

/// Donne à chaque type son nom publié.
pub(super) fn simplify(document: &mut Value) {
    let mut schemas = take(document, "/components/schemas");
    let used = used(&document["paths"], &schemas);
    schemas.retain(|name, _| used.contains(name));
    let mut ambiguous = BTreeSet::new();
    let (renames, published) = loop {
        let renames: Renames = schemas
            .keys()
            .map(|name| (name.clone(), published_name(name, &ambiguous)))
            .collect();
        let mut published = Schemas::new();
        let mut conflicts = BTreeSet::new();
        for (name, schema) in &schemas {
            let mut schema = schema.clone();
            rename(&mut schema, &renames);
            let previous = published.insert(renames[name].clone(), schema.clone());
            if previous.is_some_and(|previous| previous != schema) {
                conflicts.insert(short(name).to_owned());
            }
        }
        // Un type qui en cite un autre devient ambigu à son tour : on recommence.
        let known = ambiguous.len();
        ambiguous.extend(conflicts);
        if ambiguous.len() == known {
            break (renames, published);
        }
    };
    rename(&mut document["paths"], &renames);
    document["components"]["schemas"] = Value::Object(published);
}

/// Types cités par les URL, directement ou par un autre type.
fn used(paths: &Value, schemas: &Schemas) -> BTreeSet<String> {
    let mut used = BTreeSet::new();
    let mut waiting = vec![paths];
    while let Some(value) = waiting.pop() {
        match value {
            Value::String(text) => {
                let name = text.strip_prefix(REFERENCE);
                let found = name.and_then(|name| schemas.get_key_value(name));
                if let Some((name, schema)) = found
                    && used.insert(name.clone())
                {
                    waiting.push(schema);
                }
            }
            Value::Array(items) => waiting.extend(items),
            Value::Object(fields) => waiting.extend(fields.values()),
            _ => {}
        }
    }
    used
}

fn short(name: &str) -> &str {
    name.rsplit('.').next().unwrap_or(name)
}

/// `Produit`, ou `CatalogueProduitsProduit` si un autre module nomme ainsi un type différent.
fn published_name(name: &str, ambiguous: &BTreeSet<String>) -> String {
    let short = short(name);
    if !ambiguous.contains(short) {
        return short.to_owned();
    }
    let words = name.split(['.', '_']);
    let capitalize = |word: &str| {
        let mut letters = word.chars();
        let first = letters.next().map(|letter| letter.to_ascii_uppercase());
        first.into_iter().chain(letters).collect::<String>()
    };
    words.map(capitalize).collect()
}
