//! Client séparé, comme React, dont l'application sert les fichiers construits.
//!
//! Il a la même origine que l'API : mêmes cookies, aucune ouverture à d'autres sites.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use axum::Router;
use axum::extract::State;
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Redirect, Response};
use axum::routing::get;
use tower::ServiceBuilder;
use tower_http::services::ServeDir;

use crate::{Error, ErrorKind};

/// Dossier des fichiers construits.
pub const DIRECTORY_VARIABLE: &str = "FW_CLIENT_DIR";
const DEFAULT_DIRECTORY: &str = "client/dist";

type Directory = State<Arc<Path>>;

/// Routes du client, sous `/app/`. `is_home` y renvoie aussi l'adresse `/`.
///
/// Les fichiers sont publics : les droits sont vérifiés par l'API.
pub fn router(is_home: bool) -> Router {
    let directory = std::env::var_os(DIRECTORY_VARIABLE);
    let directory = directory.map_or_else(|| PathBuf::from(DEFAULT_DIRECTORY), PathBuf::from);
    routes(&directory, is_home)
}

fn routes(directory: &Path, is_home: bool) -> Router {
    let page = get(page).with_state(Arc::from(directory));
    // Leur nom contient une empreinte du contenu : un fichier ne change jamais.
    let assets = ServiceBuilder::new()
        .map_response(keep_forever)
        .service(ServeDir::new(directory.join("assets")).append_index_html_on_directories(false));
    let files = ServeDir::new(directory).append_index_html_on_directories(false);
    let client = Router::new()
        .route("/", page.clone())
        .route("/index.html", page.clone())
        .nest_service("/assets", assets)
        // Une adresse inconnue des fichiers est un écran du client.
        .fallback_service(files.fallback(page));
    let router = Router::new().nest_service("/app", client);
    if is_home {
        router.route("/", get(|| async { Redirect::temporary("/app/") }))
    } else {
        router
    }
}

async fn page(State(directory): Directory) -> Response {
    match tokio::fs::read(directory.join("index.html")).await {
        Ok(content) => {
            let headers = [
                (header::CONTENT_TYPE, "text/html; charset=utf-8"),
                // Elle cite les fichiers de la version en cours.
                (header::CACHE_CONTROL, "no-cache"),
            ];
            (headers, content).into_response()
        }
        Err(error) => {
            tracing::warn!("client absent de {} : {error}", directory.display());
            let message = "le client n'est pas construit : lancer npm run build dans client";
            Error::new(ErrorKind::NotFound, message).into_response()
        }
    }
}

fn keep_forever<B>(mut response: axum::http::Response<B>) -> axum::http::Response<B> {
    if response.status() == StatusCode::OK {
        let forever = HeaderValue::from_static("public, max-age=31536000, immutable");
        response
            .headers_mut()
            .insert(header::CACHE_CONTROL, forever);
    }
    response
}

#[cfg(test)]
mod tests {
    use axum::body::Body;
    use axum::http::Request;
    use tower::ServiceExt;

    use super::*;

    async fn read(router: &Router, path: &str) -> (u16, String, String) {
        let request = Request::get(path).body(Body::empty()).unwrap();
        let response = router.clone().oneshot(request).await.unwrap();
        let status = response.status().as_u16();
        let text = |name| {
            let value = response.headers().get(name);
            value.map_or("", |value| value.to_str().unwrap()).to_owned()
        };
        let detail = if status == 200 {
            text(header::CACHE_CONTROL)
        } else {
            text(header::LOCATION)
        };
        let body = axum::body::to_bytes(response.into_body(), usize::MAX).await;
        (
            status,
            detail,
            String::from_utf8(body.unwrap().to_vec()).unwrap(),
        )
    }

    #[tokio::test]
    async fn sert_les_ecrans_et_les_fichiers() {
        let parent = tempfile::tempdir().unwrap();
        let directory = parent.path().join("dist");
        std::fs::create_dir_all(directory.join("assets")).unwrap();
        std::fs::write(parent.path().join("secret"), "secret").unwrap();
        std::fs::write(directory.join("index.html"), "page").unwrap();
        std::fs::write(directory.join("icone.svg"), "icone").unwrap();
        std::fs::write(directory.join("assets/a-1.js"), "script").unwrap();
        let router = routes(&directory, true);
        for path in [
            "/app",
            "/app/",
            "/app/index.html",
            "/app/catalogue/produits/3",
        ] {
            let (status, cache, body) = read(&router, path).await;
            assert_eq!(
                (status, &*cache, &*body),
                (200, "no-cache", "page"),
                "{path}"
            );
        }
        let (status, cache, body) = read(&router, "/app/assets/a-1.js").await;
        assert_eq!((status, &*body), (200, "script"));
        assert!(cache.contains("immutable"));
        assert_eq!(read(&router, "/app/icone.svg").await.2, "icone");
        // Un script absent ne doit pas recevoir une page HTML.
        assert_eq!(read(&router, "/app/assets/b-2.js").await.0, 404);
        for path in ["/app/%2e%2e/secret", "/app/assets/%2e%2e/%2e%2e/secret"] {
            assert!(!read(&router, path).await.2.contains("secret"), "{path}");
        }
        assert_eq!(read(&router, "/").await.1, "/app/");
        assert_eq!(read(&routes(&directory, false), "/").await.0, 404);
    }

    #[tokio::test]
    async fn explique_un_client_absent() {
        let parent = tempfile::tempdir().unwrap();
        let (status, _, body) = read(&routes(parent.path(), true), "/app/").await;
        assert_eq!(status, 404);
        assert!(body.contains("npm run build"), "{body}");
    }
}
