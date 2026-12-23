//! Description des URL, indépendante de leur répartition entre processus.

use axum::http::{Method, StatusCode};
use serde_json::{Map, Value, json};
use utoipa::openapi::path::ParameterIn;
use utoipa::{IntoParams, ToSchema};

use crate::access::Access;
use crate::page::Total;

const REFERENCE: &str = "#/components/schemas/";

/// Description d'une URL.
#[derive(Debug, Clone, PartialEq)]
pub struct Operation {
    /// Méthode HTTP.
    pub method: Method,
    /// Chemin complet, préfixes compris.
    pub path: String,
    /// Règle appliquée.
    pub access: Access,
    parameters: Vec<Value>,
    request: Option<Value>,
    response: Option<(StatusCode, Option<Value>)>,
    is_counted: bool,
}

impl Operation {
    pub(crate) fn new(method: Method, path: &str, access: Access) -> Self {
        Self {
            method,
            path: path.to_owned(),
            access,
            parameters: Vec::new(),
            request: None,
            response: None,
            is_counted: false,
        }
    }

    fn describe(&self) -> Value {
        let (status, content) = match &self.response {
            Some((status, content)) => (*status, content.as_ref()),
            None => (StatusCode::OK, None),
        };
        let mut success = json!({ "description": "Succès" });
        if let Some(schema) = content {
            success["content"] = json!({ "application/json": { "schema": schema } });
        }
        if self.is_counted {
            success["headers"] = json!({
                Total::HEADER.as_str(): {
                    "description": "Nombre total d'éléments",
                    "schema": { "type": "integer", "minimum": 0 },
                },
            });
        }
        let mut responses = Map::from_iter([(status.as_u16().to_string(), success)]);
        let mut refuse = |status: u16, description: &str| {
            let content = json!({ "application/json": { "schema": reference("Erreur") } });
            let response = json!({ "description": description, "content": content });
            responses.insert(status.to_string(), response);
        };
        let path_parameters = path_parameters(&self.path);
        if self.request.is_some() || !path_parameters.is_empty() || !self.parameters.is_empty() {
            refuse(422, "Demande incorrecte");
        }
        if !path_parameters.is_empty() {
            refuse(404, "Élément introuvable");
        }
        if self.access != Access::Public {
            refuse(401, "Connexion requise");
        }
        if let Access::Role(_) = self.access {
            refuse(403, "Droit insuffisant");
        }
        let tag = self.path.split('/').find(|part| !part.is_empty());
        let mut operation = json!({
            "tags": [tag.unwrap_or("application")],
            "description": access(self.access),
            "parameters": path_parameters.iter().chain(&self.parameters).collect::<Vec<_>>(),
            "responses": responses,
        });
        if self.access != Access::Public {
            operation["security"] = json!([{ "session": [] }]);
        }
        if let Some(schema) = &self.request {
            let content = json!({ "schema": schema });
            operation["requestBody"] = json!({
                "required": true,
                "content": {
                    "application/json": content,
                    "application/x-www-form-urlencoded": content,
                },
            });
        }
        operation
    }
}

fn access(access: Access) -> String {
    match access {
        Access::Public => "Accès : ouvert à tous".to_owned(),
        Access::Authenticated => "Accès : personnes connectées".to_owned(),
        Access::Role(role) => format!("Accès : rôle {role}"),
    }
}

fn path_parameters(path: &str) -> Vec<Value> {
    let names = path
        .split('/')
        .filter_map(|part| part.strip_prefix('{')?.strip_suffix('}'));
    let names = names.map(|name| name.trim_start_matches('*'));
    names
        .map(|name| json!({ "name": name, "in": "path", "required": true, "schema": { "type": "string" } }))
        .collect()
}

fn reference(name: &str) -> Value {
    json!({ "$ref": format!("{REFERENCE}{name}") })
}

/// URL et types d'un ensemble de routes.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Document {
    pub(crate) operations: Vec<Operation>,
    schemas: Map<String, Value>,
}

impl Document {
    pub(crate) fn parameters<T: IntoParams>(&mut self) {
        if let Some(operation) = self.operations.last_mut() {
            let parameters = T::into_params(|| Some(ParameterIn::Query)).into_iter();
            operation
                .parameters
                .extend(parameters.filter_map(|p| serde_json::to_value(p).ok()));
        }
    }

    pub(crate) fn accepts<T: ToSchema>(&mut self) {
        let schema = self.register::<T>();
        if let Some(operation) = self.operations.last_mut() {
            operation.request = Some(schema);
        }
    }

    pub(crate) fn returns<T: ToSchema>(&mut self, status: StatusCode, is_list: bool) {
        let mut schema = self.register::<T>();
        if is_list {
            schema = json!({ "type": "array", "items": schema });
        }
        self.answers(status, Some(schema));
    }

    pub(crate) fn answers(&mut self, status: StatusCode, content: Option<Value>) {
        if let Some(operation) = self.operations.last_mut() {
            operation.response = Some((status, content));
        }
    }

    pub(crate) fn counted(&mut self) {
        if let Some(operation) = self.operations.last_mut() {
            operation.is_counted = true;
        }
    }

    fn register<T: ToSchema>(&mut self) -> Value {
        let mut schemas = vec![(T::name().into_owned(), T::schema())];
        T::schemas(&mut schemas);
        for (name, schema) in schemas {
            if let Ok(schema) = serde_json::to_value(schema) {
                self.schemas.insert(name, schema);
            }
        }
        reference(&T::name())
    }

    /// Ajoute d'autres routes, sous un préfixe éventuel.
    pub(crate) fn extend(&mut self, prefix: &str, other: Self) {
        let renames = conflicts(&self.schemas, &other.schemas);
        for mut operation in other.operations {
            // Axum sert la racine d'un préfixe sans barre finale.
            if !prefix.is_empty() {
                operation.path = format!("{prefix}{}", operation.path.trim_end_matches('/'));
            }
            let response = operation
                .response
                .iter_mut()
                .filter_map(|(_, content)| content.as_mut());
            for schema in operation.request.iter_mut().chain(response) {
                rename(schema, &renames);
            }
            self.operations.push(operation);
        }
        merge_schemas(&mut self.schemas, other.schemas, &renames);
    }

    /// Document OpenAPI 3.1 complet.
    #[must_use]
    pub fn to_openapi(&self) -> Value {
        let mut paths = Map::new();
        for operation in &self.operations {
            let methods = paths
                .entry(operation.path.clone())
                .or_insert_with(|| json!({}));
            methods[operation.method.as_str().to_lowercase()] = operation.describe();
        }
        let mut schemas = self.schemas.clone();
        schemas.insert("Erreur".to_owned(), error_schema());
        json!({
            "openapi": "3.1.0",
            "info": { "title": "API", "version": "1" },
            "paths": paths,
            "components": {
                "schemas": schemas,
                "securitySchemes": {
                    "session": { "type": "apiKey", "in": "cookie", "name": crate::access::cookie::SESSION.name() },
                },
            },
        })
    }
}

fn error_schema() -> Value {
    json!({
        "type": "object",
        "required": ["kind", "message"],
        "properties": {
            "kind": { "type": "string" },
            "message": { "type": "string" },
            "fields": { "type": "object", "additionalProperties": { "type": "string" } },
        },
    })
}

type Renames = Vec<(String, String)>;

/// Deux modules peuvent nommer de la même façon deux types différents.
fn conflicts(known: &Map<String, Value>, added: &Map<String, Value>) -> Renames {
    let mut renames = Renames::new();
    for (name, schema) in added {
        if known.get(name).is_some_and(|existing| existing != schema) {
            let is_free = |name: &String| !known.contains_key(name) && !added.contains_key(name);
            let mut candidates = (2..).map(|number| format!("{name}{number}"));
            if let Some(new) = candidates.find(is_free) {
                renames.push((name.clone(), new));
            }
        }
    }
    renames
}

/// Change le nom des types cités, à toute profondeur.
fn rename(value: &mut Value, renames: &Renames) {
    match value {
        Value::String(text) => {
            let name = text.strip_prefix(REFERENCE);
            if let Some((_, new)) = renames.iter().find(|(old, _)| name == Some(old)) {
                *text = format!("{REFERENCE}{new}");
            }
        }
        Value::Array(items) => items.iter_mut().for_each(|item| rename(item, renames)),
        Value::Object(fields) => fields.values_mut().for_each(|field| rename(field, renames)),
        _ => {}
    }
}

fn merge_schemas(known: &mut Map<String, Value>, added: Map<String, Value>, renames: &Renames) {
    for (name, mut schema) in added {
        rename(&mut schema, renames);
        let new = renames.iter().find(|(old, _)| *old == name);
        known.insert(new.map_or(name, |(_, new)| new.clone()), schema);
    }
}

/// Réunit le document d'un service avec celui de l'application.
#[cfg_attr(not(feature = "remote"), allow(dead_code))]
pub(super) fn merge(document: &mut Value, mut service: Value) {
    let take = |value: &mut Value, pointer: &str| match value.pointer_mut(pointer).map(Value::take)
    {
        Some(Value::Object(object)) => object,
        _ => Map::new(),
    };
    let added = take(&mut service, "/components/schemas");
    let mut known = take(document, "/components/schemas");
    let renames = conflicts(&known, &added);
    merge_schemas(&mut known, added, &renames);
    document["components"]["schemas"] = Value::Object(known);
    for (path, mut methods) in take(&mut service, "/paths") {
        rename(&mut methods, &renames);
        document["paths"][path] = methods;
    }
}
