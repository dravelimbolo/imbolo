//! Description des URL, indépendante de leur répartition entre processus.

use axum::http::{Method, StatusCode};
use serde_json::{Map, Value, json};
use utoipa::openapi::path::ParameterIn;
use utoipa::{IntoParams, ToSchema};

use crate::access::Access;
use crate::page::Total;

use super::schemas::{self, Schemas, reference};

const BINARY: &str = "application/octet-stream";
const FORM: &str = "application/x-www-form-urlencoded";

/// Contenu d'un fichier.
fn binary() -> Value {
    json!({ "type": "string", "format": "binary" })
}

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

    /// Nom stable et unique, par exemple `get_catalogue_produits_by_id`.
    fn name(&self) -> String {
        let method = self.method.as_str().to_lowercase();
        let parts = self.path.split('/').filter(|part| !part.is_empty());
        let words = parts.map(|part| {
            let name = part.trim_matches(['{', '}', '*']);
            let name = name.replace(|letter: char| !letter.is_ascii_alphanumeric(), "_");
            if part.starts_with('{') {
                format!("by_{name}")
            } else {
                name
            }
        });
        [method]
            .into_iter()
            .chain(words)
            .collect::<Vec<_>>()
            .join("_")
    }

    fn describe(&self) -> Value {
        let (status, content) = match &self.response {
            Some((status, content)) => (*status, content.as_ref()),
            None => (StatusCode::OK, None),
        };
        let mut success = json!({ "description": "Succès" });
        if let Some(schema) = content {
            success["content"] = content_of(schema, &["application/json"]);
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
        let mut refuse = |status: &str, description: &str| {
            let content = json!({ "application/json": { "schema": reference("Erreur") } });
            let response = json!({ "description": description, "content": content });
            responses.insert(status.to_string(), response);
        };
        let path_parameters = path_parameters(&self.path);
        if self.request.is_some() || !path_parameters.is_empty() || !self.parameters.is_empty() {
            refuse("422", "Demande incorrecte");
        }
        if !path_parameters.is_empty() {
            refuse("404", "Élément introuvable");
        }
        if self.access != Access::Public {
            refuse("401", "Connexion requise");
        }
        if let Access::Role(_) = self.access {
            refuse("403", "Droit insuffisant");
        }
        refuse("default", "Autre erreur");
        let tag = self.path.split('/').find(|part| !part.is_empty());
        let mut operation = json!({
            "operationId": self.name(),
            "tags": [tag.unwrap_or("application")],
            "description": access(self.access),
            "parameters": path_parameters.iter().chain(&self.parameters).collect::<Vec<_>>(),
            "responses": responses,
        });
        if self.access != Access::Public {
            operation["security"] = json!([{ "session": [] }]);
        }
        if let Some(schema) = &self.request {
            let content = content_of(schema, &["application/json", FORM]);
            operation["requestBody"] = json!({ "required": true, "content": content });
        }
        operation
    }
}

/// Un fichier a son propre type, quel que soit celui des autres contenus.
fn content_of(schema: &Value, media_types: &[&str]) -> Value {
    let media_types = if *schema == binary() {
        &[BINARY]
    } else {
        media_types
    };
    let types = media_types.iter();
    types
        .map(|name| ((*name).to_owned(), json!({ "schema": schema })))
        .collect::<Map<_, _>>()
        .into()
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

/// URL et types d'un ensemble de routes.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Document {
    pub(crate) operations: Vec<Operation>,
    schemas: Schemas,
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

    pub(crate) fn accepts_file(&mut self) {
        if let Some(operation) = self.operations.last_mut() {
            operation.request = Some(binary());
        }
    }

    pub(crate) fn returns_file(&mut self) {
        self.answers(StatusCode::OK, Some(binary()));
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
        let schema = serde_json::to_value(T::schema()).unwrap_or_default();
        if schemas::is_simple(&schema) {
            return schema;
        }
        self.schemas.insert(T::name().into_owned(), schema);
        let mut children = Vec::new();
        T::schemas(&mut children);
        for (name, schema) in children {
            if let Ok(schema) = serde_json::to_value(schema) {
                self.schemas.insert(name, schema);
            }
        }
        reference(&T::name())
    }

    /// Ajoute d'autres routes, sous un préfixe éventuel.
    pub(crate) fn extend(&mut self, prefix: &str, other: Self) {
        let renames = schemas::placed_under(prefix, &self.schemas, &other.schemas);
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
                schemas::rename(schema, &renames);
            }
            self.operations.push(operation);
        }
        schemas::merge(&mut self.schemas, other.schemas, &renames);
    }

    /// Document OpenAPI 3.1 complet.
    #[must_use]
    pub fn to_openapi(&self) -> Value {
        let mut document = self.to_qualified();
        schemas::simplify(&mut document);
        document
    }

    /// Document où chaque type garde le nom de son module, pour être réuni avec d'autres.
    pub(super) fn to_qualified(&self) -> Value {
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
