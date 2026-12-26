use axum::Router;
use axum::body::Body;
use axum::http::{HeaderMap, Request, StatusCode, header};
use axum::response::Response;
use tower::ServiceExt;

use super::*;
use crate::access::{Access, Routes};

const BROWSER: &str = "text/html,application/xhtml+xml,*/*;q=0.8";
const PAGES: Pages = Pages {
    error: |view| format!("<h1>{} {}</h1>", view.status, view.message),
    sign_in: Some("/connexion"),
};

/// Gabarit impossible à rendre.
struct Broken;

impl Display for Broken {
    fn fmt(&self, _: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        Err(std::fmt::Error)
    }
}

fn application() -> Router {
    let guard = Guard::new(|_| async {
        let roles = vec!["redacteur".to_owned()];
        Ok(Identity {
            id: 7,
            roles,
            permissions: Vec::new(),
        })
    });
    let visitor = async |frame: Frame| {
        Page(format!(
            "{} {}",
            frame.allows(Access::Authenticated),
            frame.allows(Access::Role("redacteur"))
        ))
    };
    let position = async |frame: Frame| {
        let (inside, other) = (frame.is_current("/a/pages"), frame.is_current("/a/page"));
        Page(format!("{inside} {other} {}", frame.notice()))
    };
    let routes = Routes::new()
        .page("/", Access::Public, visitor)
        .page("/moi", Access::Authenticated, visitor)
        .action("/moi", Access::Authenticated, async || {
            go_to("/moi?page=1&avis=cree")
        })
        .page("/admin", Access::Role("admin"), async || Page("non"))
        .page("/casse", Access::Public, async || Page(Broken))
        .page("/refus", Access::Public, async || {
            (StatusCode::UNPROCESSABLE_ENTITY, Page("formulaire"))
        })
        .nest(
            "/a",
            Routes::new().page("/pages/1", Access::Public, position),
        )
        .asset("/style.css", "text/css; charset=utf-8", "p{}");
    assert!(routes.operations().is_empty());
    let layer = axum::middleware::from_fn_with_state(PAGES, present);
    routes.into_router(guard).layer(layer)
}

async fn call(
    method: &str,
    path: &str,
    headers: &[(&str, &str)],
) -> (StatusCode, HeaderMap, String) {
    let mut request = Request::builder().method(method).uri(path);
    for (name, value) in headers {
        request = request.header(*name, *value);
    }
    let request = request.body(Body::empty()).unwrap();
    let response: Response = application().oneshot(request).await.unwrap();
    let (parts, body) = response.into_parts();
    let bytes = axum::body::to_bytes(body, usize::MAX).await.unwrap();
    let text = String::from_utf8(bytes.to_vec()).unwrap();
    (parts.status, parts.headers, text)
}

const ACCEPT: (&str, &str) = ("accept", BROWSER);
const SESSION: (&str, &str) = ("cookie", "__Host-session=jeton");

#[tokio::test]
async fn une_page_n_est_jamais_mise_en_cache() {
    let (status, headers, body) = call("GET", "/", &[]).await;
    assert_eq!((status, body.as_str()), (StatusCode::OK, "false false"));
    assert_eq!(headers[header::CACHE_CONTROL], "no-store");
    assert_eq!(headers[header::CONTENT_TYPE], "text/html; charset=utf-8");
}

#[tokio::test]
async fn reconnait_la_personne_sur_une_page_publique() {
    assert_eq!(call("GET", "/", &[SESSION]).await.2, "true true");
    assert_eq!(call("GET", "/moi", &[SESSION]).await.2, "true true");
}

#[tokio::test]
async fn situe_la_page_dans_l_application() {
    let (_, _, body) = call("GET", "/a/pages/1?avis=cree", &[]).await;
    assert_eq!(body, "true false cree");
}

#[tokio::test]
async fn renvoie_vers_la_connexion_puis_vers_la_page_demandee() {
    let (status, headers, _) = call("GET", "/moi?page=2&tri=nom", &[ACCEPT]).await;
    assert_eq!(status, StatusCode::SEE_OTHER);
    let expected = "/connexion?suite=%2Fmoi%3Fpage%3D2%26tri%3Dnom";
    assert_eq!(headers[header::LOCATION], expected);
    let (_, headers, _) = call("POST", "/moi", &[ACCEPT]).await;
    assert_eq!(headers[header::LOCATION], "/connexion");
}

#[tokio::test]
async fn l_api_garde_ses_erreurs_en_json() {
    for accept in ["*/*", "application/json"] {
        let (status, _, body) = call("GET", "/moi", &[("accept", accept)]).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
        assert!(body.contains("\"unauthenticated\""), "{body}");
    }
}

#[tokio::test]
async fn presente_les_erreurs_dans_une_page() {
    let (status, _, body) = call("GET", "/admin", &[ACCEPT, SESSION]).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(body, "<h1>403 droit insuffisant</h1>");
    let (_, headers, body) = call("GET", "/absent", &[ACCEPT]).await;
    assert_eq!(body, "<h1>404 cette adresse n'existe pas</h1>");
    assert_eq!(headers[header::CACHE_CONTROL], "no-store");
    let (_, _, body) = call("GET", "/casse", &[ACCEPT]).await;
    assert_eq!(body, "<h1>500 erreur interne</h1>");
    // Un formulaire réaffiché avec ses erreurs est déjà une page.
    let (status, _, body) = call("GET", "/refus", &[ACCEPT]).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body, "formulaire");
}

#[tokio::test]
async fn sert_un_fichier_et_evite_de_le_renvoyer() {
    let (status, headers, body) = call("GET", "/style.css", &[]).await;
    assert_eq!((status, body.as_str()), (StatusCode::OK, "p{}"));
    assert_eq!(headers[header::CACHE_CONTROL], "no-cache");
    let tag = headers[header::ETAG].to_str().unwrap();
    let (status, _, body) = call("GET", "/style.css", &[("if-none-match", tag)]).await;
    assert_eq!((status, body.as_str()), (StatusCode::NOT_MODIFIED, ""));
}

#[tokio::test]
async fn revient_seulement_dans_l_application() {
    let (status, headers, _) = call("POST", "/moi", &[SESSION]).await;
    assert_eq!(status, StatusCode::SEE_OTHER);
    assert_eq!(headers[header::LOCATION], "/moi?page=1&avis=cree");
    for path in [
        "",
        "moi",
        "//mechant.fr",
        "/\\mechant.fr",
        "/\t/mechant.fr",
        "/\n/mechant.fr",
        "https://mechant.fr",
        "javascript:alert(1)",
        "/é",
    ] {
        assert_eq!(local(path), None, "{path}");
        assert!(go_to(path).is_err(), "{path}");
    }
}

#[tokio::test]
async fn compte_les_ressources_lisibles_et_supporte_une_panne() {
    let guard = Guard::new(|_| async {
        let roles = Vec::new();
        Ok(Identity {
            id: 7,
            roles,
            permissions: Vec::new(),
        })
    });
    let routes = Routes::new()
        .get("/stock", Access::Authenticated, async || (Total(42), "[]"))
        .get("/paie", Access::Role("admin"), async || (Total(1), "[]"))
        .get("/ecrit", Access::Public, async || "[]")
        .get("/lent", Access::Public, async || {
            std::future::pending::<()>().await;
        })
        .get("/panne", Access::Public, async || {
            Error::new(ErrorKind::Unavailable, "service arrêté")
        });
    let entry = |title, api| Entry {
        title,
        page: "/",
        api,
    };
    let entries = [
        entry("Stock", "/stock"),
        entry("Paie", "/paie"),
        entry("Écrit", "/ecrit"),
        entry("Lent", "/lent"),
        entry("Panne", "/panne"),
    ];
    let site = Site::new(routes.into_router(guard), &entries);
    let request = Request::builder().header(header::COOKIE, SESSION.1);
    let (mut parts, _) = request.body(Body::empty()).unwrap().into_parts();
    let Ok(Overview(counts)) = Overview::from_request_parts(&mut parts, &site).await;
    let counts: Vec<_> = counts
        .iter()
        .map(|(entry, count)| (entry.title, *count))
        .collect();
    let expected = [
        ("Stock", Count::Known(42)),
        ("Écrit", Count::Unknown),
        ("Lent", Count::Unavailable),
        ("Panne", Count::Unavailable),
    ];
    assert_eq!(counts, expected);
}
