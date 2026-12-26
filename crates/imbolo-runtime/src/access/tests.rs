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
        .put("/{id}", Access::Permission("articles.modifier"), count)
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
            "admin" => vec![ADMINISTRATOR.to_owned()],
            "correcteur" => {
                let permissions = vec!["articles.modifier".to_owned()];
                return Ok(Identity {
                    id: 8,
                    roles: Vec::new(),
                    permissions,
                });
            }
            "panne" => return Err(Error::new(ErrorKind::Unavailable, "panne")),
            _ => return Err(Error::new(ErrorKind::Unauthenticated, "inconnu")),
        };
        Ok(Identity {
            id: 7,
            roles,
            permissions: Vec::new(),
        })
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
        let path = &format!("{API_PREFIX}{path}");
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
    // Un rôle est exact, alors que l'administrateur a tous les droits.
    expect(Method::POST, "/articles", "admin", 403, 0).await;
    expect(Method::PUT, "/articles/1", "admin", 200, 1).await;
    expect(Method::PUT, "/articles/1", "correcteur", 200, 1).await;
    expect(Method::PUT, "/articles/1", "redacteur", 403, 0).await;
    expect(Method::PUT, "/articles/1", "", 401, 0).await;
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
    let forgotten = axum::Router::new().nest(API_PREFIX, routes(&calls).api);
    for router in [closed, forgotten] {
        assert_eq!(
            status(&router, Method::GET, "/api/v1/articles", "").await,
            200
        );
        assert_eq!(
            status(&router, Method::POST, "/api/v1/articles", "redacteur").await,
            401
        );
        assert_eq!(
            status(&router, Method::DELETE, "/api/v1/articles/1", "lecteur").await,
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

/// Une page n'est pas un contrat : seule l'API porte une version.
#[tokio::test]
async fn versionne_l_api_et_pas_les_pages() {
    let routes = Routes::<()>::new()
        .get("/", Access::Public, async || "api")
        .page("/pages", Access::Public, async || "page");
    let router = Routes::<()>::new().nest("/articles", routes);
    let router = router.into_router(Guard::closed());
    for (path, expected) in [
        ("/api/v1/articles", 200),
        ("/articles", 404),
        ("/articles/pages", 200),
        ("/api/v1/articles/pages", 404),
    ] {
        assert_eq!(
            status(&router, Method::GET, path, "").await,
            expected,
            "{path}"
        );
    }
}

#[test]
fn personne_ne_passe_une_action_absente() {
    let administrator = Identity {
        id: 1,
        roles: vec![ADMINISTRATOR.to_owned()],
        permissions: Vec::new(),
    };
    assert!(administrator.passes(Access::Permission("articles.modifier")));
    assert!(!administrator.passes(Access::Nobody));
}
