//! Pages de documentation servies par l'application.

use std::sync::Arc;

use axum::extract::{Path, RawQuery, State};
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Redirect, Response};
use axum::routing::get;
use axum::{Json, Router};
use serde_json::Value;
use utoipa_swagger_ui::Config;

use super::Document;
use super::document::finish;
#[cfg(feature = "remote")]
use super::schemas;
use crate::Result;
#[cfg(feature = "remote")]
use crate::remote::DocumentSource;

const DOCUMENT_PATH: &str = "/openapi.json";
const QUALIFIED: &str = "noms-complets";
/// Document d'un service, dont les types gardent leur module jusqu'à la réunion.
#[cfg(feature = "remote")]
const QUALIFIED_PATH: &str = "/openapi.json?noms-complets";
/// L'interface pose des styles et des images en ligne. Cette règle ne vaut que pour elle.
const PAGE_POLICY: &str = "default-src 'self'; img-src 'self' data:; style-src 'self' 'unsafe-inline'; object-src 'none'; base-uri 'self'; frame-ancestors 'none'";

/// Documentation d'un processus et des services qu'il relaie.
#[derive(Clone, Default)]
pub struct Documentation {
    document: Document,
    title: Option<(&'static str, &'static str)>,
    #[cfg(feature = "remote")]
    services: Vec<DocumentSource>,
}

impl Documentation {
    /// Documente les routes de ce processus.
    #[must_use]
    pub fn new(document: Document) -> Self {
        Self {
            document,
            title: None,
            #[cfg(feature = "remote")]
            services: Vec::new(),
        }
    }

    /// Donne le nom et la version de l'application décrite.
    #[must_use]
    pub fn titled(mut self, name: &'static str, version: &'static str) -> Self {
        self.title = Some((name, version));
        self
    }

    /// Ajoute les URL d'un service, dont l'adresse est dans `variable`.
    ///
    /// # Errors
    ///
    /// Renvoie une erreur si la variable est absente.
    #[cfg(feature = "remote")]
    pub fn with_service(mut self, variable: &str) -> std::io::Result<Self> {
        self.services.push(DocumentSource::from_env(variable)?);
        Ok(self)
    }

    /// Un service injoignable donne une erreur, jamais un document incomplet.
    #[cfg_attr(not(feature = "remote"), allow(clippy::unused_async))]
    async fn read(&self, is_qualified: bool) -> Result<Value> {
        let mut document = self.document.to_qualified();
        #[cfg(feature = "remote")]
        for service in &self.services {
            schemas::unite(&mut document, service.fetch(QUALIFIED_PATH).await?);
        }
        if let Some((name, version)) = self.title {
            document["info"]["title"] = name.into();
            document["info"]["version"] = version.into();
        }
        if !is_qualified {
            finish(&mut document);
        }
        Ok(document)
    }

    pub(crate) fn router(self) -> Router {
        Router::new()
            .route(DOCUMENT_PATH, get(document))
            .route(
                "/documentation",
                get(|| async { Redirect::permanent("/documentation/") }),
            )
            .route(
                "/docs",
                get(|| async { Redirect::permanent("/documentation/") }),
            )
            .route("/documentation/", get(|| async { page("") }))
            .route(
                "/documentation/{*file}",
                get(|Path(file): Path<String>| async move { page(&file) }),
            )
            .with_state(Arc::new(self))
    }
}

async fn document(
    State(documentation): State<Arc<Documentation>>,
    RawQuery(query): RawQuery,
) -> Result<Json<Value>> {
    let is_qualified = query.is_some_and(|query| query == QUALIFIED);
    documentation.read(is_qualified).await.map(Json)
}

fn page(file: &str) -> Response {
    match utoipa_swagger_ui::serve(file, Arc::new(Config::from(DOCUMENT_PATH))) {
        Ok(Some(page)) => {
            let policy = HeaderValue::from_static(PAGE_POLICY);
            let headers = [(header::CONTENT_SECURITY_POLICY, policy)];
            let kind = [(header::CONTENT_TYPE, page.content_type)];
            (headers, kind, page.bytes.into_owned()).into_response()
        }
        Ok(None) => StatusCode::NOT_FOUND.into_response(),
        Err(error) => {
            tracing::error!("documentation : {error}");
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}
