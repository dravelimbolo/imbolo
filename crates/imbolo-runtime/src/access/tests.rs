use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use axum::Router;
use axum::body::Body;
use axum::extract::State;
use axum::http::{Method, Request, StatusCode};
use tower::ServiceExt;

use super::*;
use crate::{Error, ErrorKind};

type Calls = Arc<AtomicUsize>;

async fn count(State(calls): State<Calls>) {
    calls.fetch_add(1, Ordering::SeqCst);
}

fn routes(calls: &Calls) -> Routes {
    let articles = Routes::new()
        .get("/", Access::Public, count)
        .post("/", Access::Role("redacteur"), count)
        .delete("/{id}", Access::Authenticated, count)
        .get("/moi", Access::Authenticated, |me: Identity| async move {
            me.id.to_string()
        })
        // Erreur de développement : l'identité est demandée sur une URL publique.
        .get("/oubli", Access::Public, |me: Identity| async move {
            me.id.to_string()
        });
    Routes::new().nest("/articles", articles.with_state(Arc::clone(calls)))
}

fn guard() -> Guard {
    Guard::new(|token| async move {
        let roles = match token.as_str() {
            "lecteur" => Vec::new(),
            "redacteur" => vec!["redacteur".to_owned()],
            "panne" => return Err(Error::new(ErrorKind::Unavailable, "panne")),
            _ => return Err(Error::new(ErrorKind::Unauthenticated, "inconnu")),
        };
        Ok(Identity { id: 7, roles })
    })
}

async fn status(router: &Router, method: Method, path: &str, token: &str) -> StatusCode {
    let mut request = Request::builder().method(method).uri(path);
    if !token.is_empty() {
        request = request.header("cookie", format!("__Host-session={token}"));
    }
    let request = request.body(Body::empty()).unwrap();
    router.clone().oneshot(request).await.unwrap().status()
}

#[tokio::test]
async fn applique_la_regle_de_chaque_methode() {
    let calls = Calls::default();
    let router = routes(&calls).into_router(guard());
    let expect = async |method: Method, path: &str, token: &str, expected: u16, executed: usize| {
        calls.store(0, Ordering::SeqCst);
        let context = format!("{method} {path} {token}");
        assert_eq!(
            status(&router, method, path, token).await,
            expected,
            "{context}"
        );
        assert_eq!(calls.load(Ordering::SeqCst), executed, "{context}");
    };
    expect(Method::GET, "/articles", "", 200, 1).await;
    expect(Method::POST, "/articles", "", 401, 0).await;
    expect(Method::POST, "/articles", "faux", 401, 0).await;
    expect(Method::POST, "/articles", "lecteur", 403, 0).await;
    expect(Method::POST, "/articles", "panne", 503, 0).await;
    expect(Method::POST, "/articles", "redacteur", 200, 1).await;
    expect(Method::DELETE, "/articles/1", "", 401, 0).await;
    expect(Method::DELETE, "/articles/1", "lecteur", 200, 1).await;
    expect(Method::GET, "/articles/moi", "lecteur", 200, 0).await;
    expect(Method::GET, "/articles/oubli", "lecteur", 401, 0).await;
    expect(Method::PUT, "/articles", "redacteur", 405, 0).await;
    expect(Method::GET, "/absent", "", 404, 0).await;
}

#[tokio::test]
async fn sans_verificateur_seul_le_public_repond() {
    let calls = Calls::default();
    let closed = routes(&calls).into_router(Guard::closed());
    // Assemblage qui oublierait le vérificateur.
    let forgotten = routes(&calls).router;
    for router in [closed, forgotten] {
        assert_eq!(status(&router, Method::GET, "/articles", "").await, 200);
        assert_eq!(
            status(&router, Method::POST, "/articles", "redacteur").await,
            401
        );
        assert_eq!(
            status(&router, Method::DELETE, "/articles/1", "lecteur").await,
            401
        );
    }
}

#[test]
fn decrit_les_url_completes() {
    let routes = routes(&Calls::default());
    let found = &routes.operations()[1];
    let expected = (&Method::POST, "/articles", Access::Role("redacteur"));
    assert_eq!((&found.method, found.path.as_str(), found.access), expected);
    assert_eq!(routes.operations()[2].path, "/articles/{id}");
}
