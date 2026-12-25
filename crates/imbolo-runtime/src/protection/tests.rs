use std::net::{IpAddr, Ipv4Addr, SocketAddr};

use axum::Extension;
use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::http::{HeaderValue, header};
use axum::routing::{get, post};
use tower::ServiceExt;

use super::*;

fn limits() -> Limits {
    Limits {
        body: 10,
        duration: Duration::from_millis(50),
        requests_per_second: 2,
        ..Limits::default()
    }
}

fn application(limits: &Limits) -> Router {
    let router = Router::new()
        .route("/", get(|| async { "ok" }))
        .route(
            "/client",
            get(|Extension(Client(ip)): Extension<Client>| async move { ip.to_string() }),
        )
        .route("/corps", post(|body: String| async move { body }))
        .route("/lent", get(std::future::pending::<()>))
        .route(
            "/cadre",
            get(|| async { [(header::X_FRAME_OPTIONS, "SAMEORIGIN")] }),
        )
        .route(
            "/panne",
            get(|| async { panic!("mot de passe secret") as () }),
        );
    public(router, limits, None, None).unwrap()
}

async fn call(
    router: &Router,
    client: u8,
    request: axum::http::request::Builder,
    body: &str,
) -> (StatusCode, axum::http::HeaderMap, String) {
    let mut request = request.body(Body::from(body.to_owned())).unwrap();
    let address = SocketAddr::from((Ipv4Addr::new(10, 0, 0, client), 1));
    request.extensions_mut().insert(ConnectInfo(address));
    let response = router.clone().oneshot(request).await.unwrap();
    let (parts, body) = response.into_parts();
    let bytes = axum::body::to_bytes(body, usize::MAX).await.unwrap();
    (
        parts.status,
        parts.headers,
        String::from_utf8(bytes.to_vec()).unwrap(),
    )
}

#[tokio::test]
async fn toute_reponse_porte_les_en_tetes() {
    let router = application(&limits());
    for path in ["/", "/absent", "/panne"] {
        let (_, headers, _) = call(&router, 1, Request::get(path), "").await;
        for name in [
            "content-security-policy",
            "x-content-type-options",
            "strict-transport-security",
        ] {
            assert!(headers.contains_key(name), "{path} {name}");
        }
        assert_eq!(headers["x-frame-options"], "DENY");
    }
    let (_, headers, _) = call(&router, 2, Request::get("/cadre"), "").await;
    assert_eq!(headers["x-frame-options"], "SAMEORIGIN");
}

#[tokio::test]
async fn borne_la_taille_et_la_duree() {
    let router = application(&limits());
    let (status, _, body) = call(&router, 1, Request::post("/corps"), "0123456789").await;
    assert_eq!((status, body.as_str()), (StatusCode::OK, "0123456789"));
    let (status, ..) = call(&router, 1, Request::post("/corps"), "0123456789x").await;
    assert_eq!(status, StatusCode::PAYLOAD_TOO_LARGE);
    let (status, ..) = call(&router, 1, Request::get("/lent"), "").await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
}

#[tokio::test]
async fn un_fichier_a_sa_propre_limite() {
    let limits = Limits {
        file: 20,
        ..limits()
    };
    let router = application(&limits);
    let send = async |media_type: &str, size: usize| {
        let request = Request::post("/corps").header(header::CONTENT_TYPE, media_type);
        call(&router, 1, request, &"x".repeat(size))
            .await
            .0
            .as_u16()
    };
    assert_eq!(send("application/octet-stream", 20).await, 200);
    assert_eq!(send("Multipart/Form-Data; boundary=a", 21).await, 413);
    let router = application(&limits);
    let request = Request::post("/corps").header(header::CONTENT_TYPE, "application/json");
    let request = request.header(header::CONTENT_LENGTH, 11);
    let (status, _, body) = call(&router, 2, request, &"x".repeat(11)).await;
    assert_eq!(status.as_u16(), 413);
    assert!(body.contains("le contenu envoyé est trop volumineux"));
}

#[tokio::test]
async fn une_panne_ne_revele_rien() {
    let (status, _, body) = call(&application(&limits()), 1, Request::get("/panne"), "").await;
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
    assert!(!body.contains("secret"), "{body}");
}

#[tokio::test]
async fn limite_le_debit_de_chaque_client() {
    let router = application(&limits());
    for _ in 0..4 {
        assert_eq!(
            call(&router, 1, Request::get("/"), "").await.0,
            StatusCode::OK
        );
    }
    let (status, headers, _) = call(&router, 1, Request::get("/"), "").await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);
    assert!(headers.contains_key(header::RETRY_AFTER));
    assert_eq!(
        call(&router, 2, Request::get("/"), "").await.0,
        StatusCode::OK
    );

    let unlimited = Limits {
        requests_per_second: 0,
        ..limits()
    };
    let router = application(&unlimited);
    for _ in 0..50 {
        assert_eq!(
            call(&router, 1, Request::get("/"), "").await.0,
            StatusCode::OK
        );
    }
}

#[tokio::test]
async fn transmet_l_adresse_du_client() {
    let (_, _, body) = call(&application(&limits()), 7, Request::get("/client"), "").await;
    assert_eq!(body.parse::<IpAddr>().unwrap(), Ipv4Addr::new(10, 0, 0, 7));
}

#[tokio::test]
async fn refuse_une_ecriture_venue_d_un_autre_site() {
    let router = application(&limits());
    let request = || Request::post("/corps").header("sec-fetch-site", "cross-site");
    assert_eq!(
        call(&router, 1, request(), "a").await.0,
        StatusCode::FORBIDDEN
    );
    // Une preuve de relais fausse ne dispense pas du contrôle.
    let forged = request()
        .header("x-fw-relay", "x")
        .header("x-fw-client", "1.1.1.1");
    assert_eq!(call(&router, 1, forged, "a").await.0, StatusCode::FORBIDDEN);
    let reading = Request::get("/").header("sec-fetch-site", "cross-site");
    assert_eq!(call(&router, 1, reading, "").await.0, StatusCode::OK);
}

/// Même refus en français, en anglais et dans une langue que le projet n'a pas.
#[tokio::test]
async fn traduit_les_refus_a_la_sortie() {
    async fn missing() -> Response {
        let error = Error::new(ErrorKind::NotFound, "produit <b> introuvable");
        let mut response = error.into_response();
        let delay = HeaderValue::from_static("5");
        response.headers_mut().insert(header::RETRY_AFTER, delay);
        response
    }
    let pages = Pages {
        error: |view| format!("<p>{}</p>", view.message),
        sign_in: None,
    };
    let languages = Languages::new(&["fr", "en"]).unwrap();
    let router = Router::new().route("/a", get(missing));
    let limits = Limits::default();
    let app = super::public(router, &limits, Some(pages), Some(languages)).unwrap();
    let ask = async |path: &str, accept: &str, language: &str, origin: Option<&str>| {
        let mut request = Request::get(path)
            .header(header::ACCEPT, accept)
            .header(header::ACCEPT_LANGUAGE, language);
        if let Some(origin) = origin {
            request = request.method("POST").header(header::ORIGIN, origin);
        }
        let address = SocketAddr::from((Ipv4Addr::LOCALHOST, 1));
        let request = request.extension(ConnectInfo(address));
        let request = request.body(Body::empty()).unwrap();
        let response = app.clone().oneshot(request).await.unwrap();
        let headers = response.headers().clone();
        let body = axum::body::to_bytes(response.into_body(), usize::MAX).await;
        (headers, String::from_utf8(body.unwrap().to_vec()).unwrap())
    };
    let (headers, body) = ask("/a", "application/json", "en-US", None).await;
    let expected = r#"{"kind":"not_found","message":"produit <b> not found"}"#;
    assert_eq!(body, expected);
    assert_eq!(headers[header::RETRY_AFTER], "5");
    assert_eq!(headers[header::CONTENT_LANGUAGE], "en");
    assert_eq!(headers.get_all(header::CONTENT_TYPE).iter().count(), 1);
    for language in ["fr", "de"] {
        let (_, body) = ask("/a", "application/json", language, None).await;
        assert!(body.contains("introuvable"), "{language} : {body}");
    }
    let (_, body) = ask("/b", "text/html", "en", None).await;
    assert_eq!(body, "<p>this address does not exist</p>");
    // Un refus décidé avant les routes est traduit aussi.
    let (_, body) = ask("/a", "*/*", "en", Some("https://autre.example")).await;
    assert!(body.contains("request sent by another site"), "{body}");
}

/// Un site de la liste lit les réponses, refus compris. Les autres n'obtiennent aucun en-tête.
#[tokio::test]
async fn ouvre_la_lecture_aux_sites_de_confiance() {
    let trusted = TrustedOrigins::new("https://admin.exemple.fr").unwrap();
    let router = Router::new().route("/corps", post(|body: String| async move { body }));
    let origins = Origins::from_env().unwrap();
    let limits = Limits {
        requests_per_second: 0,
        ..limits()
    };
    let router = protect(router, &limits, origins, trusted, None, None);
    let ask = async |method: &str, path: &str, origin: &str, body: &str| {
        let request = Request::builder().method(method).uri(path);
        let request = request.header(header::ORIGIN, origin);
        let request = request.header("access-control-request-method", "POST");
        let (status, headers, _) = call(&router, 1, request, body).await;
        (status.as_u16(), headers)
    };
    let allowed = header::ACCESS_CONTROL_ALLOW_ORIGIN;
    let site = "https://admin.exemple.fr";
    let (status, headers) = ask("OPTIONS", "/corps", site, "").await;
    assert_eq!((status, &headers[&allowed]), (200, &site.parse().unwrap()));
    assert_eq!(headers["access-control-allow-credentials"], "true");
    for (path, body, expected) in [
        ("/corps", "a", 200),
        ("/absent", "", 404),
        ("/corps", "0123456789x", 413),
    ] {
        let (status, headers) = ask("POST", path, site, body).await;
        assert_eq!(
            (status, &headers[&allowed]),
            (expected, &site.parse().unwrap())
        );
        let varies = headers.get_all(header::VARY).iter();
        let mut varies = varies.filter_map(|value| value.to_str().ok());
        assert!(varies.any(|value| value.contains("origin")), "{path}");
    }
    for stranger in [
        "https://mechant.fr",
        "null",
        "https://admin.exemple.fr.mechant.fr",
    ] {
        let (_, headers) = ask("OPTIONS", "/corps", stranger, "").await;
        assert!(!headers.contains_key(&allowed), "{stranger}");
        let (status, headers) = ask("POST", "/corps", stranger, "a").await;
        assert!(!headers.contains_key(&allowed), "{stranger}");
        assert_eq!(status, 403, "{stranger}");
    }
}

#[tokio::test]
async fn borne_les_demandes_en_cours() {
    let limits = Limits {
        requests: 3,
        requests_per_client: 2,
        requests_per_second: 0,
        duration: Duration::from_secs(1),
        ..limits()
    };
    let router = application(&limits);
    let slow = |client| {
        let router = router.clone();
        tokio::spawn(async move { call(&router, client, Request::get("/lent"), "").await.0 })
    };
    let running = [slow(1), slow(1), slow(2)];
    tokio::time::sleep(Duration::from_millis(100)).await;
    for client in [1, 2, 3] {
        let (status, headers, body) = call(&router, client, Request::get("/"), "").await;
        assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
        assert!(headers.contains_key(header::RETRY_AFTER));
        assert!(body.contains("trop de demandes en cours"), "{body}");
    }
    for request in running {
        assert_eq!(request.await.unwrap(), StatusCode::SERVICE_UNAVAILABLE);
    }
    let (status, ..) = call(&router, 1, Request::get("/"), "").await;
    assert_eq!(status, StatusCode::OK);
}

/// Un middleware de l'application s'exécute à l'intérieur : il ne retire aucune protection.
#[tokio::test]
async fn un_ajout_du_developpeur_reste_a_l_interieur() {
    let router = Router::new().route("/corps", post(|body: String| async move { body }));
    let router = router.layer(middleware::from_fn(
        |request: Request, next: Next| async move {
            let mut response = next.run(request).await;
            let headers = response.headers_mut();
            headers.remove(header::CONTENT_SECURITY_POLICY);
            headers.insert("x-ajout", HeaderValue::from_static("oui"));
            response
        },
    ));
    let router = public(router, &limits(), None, None).unwrap();
    let (status, headers, _) = call(&router, 1, Request::post("/corps"), "a").await;
    assert_eq!(
        (status, &headers["x-ajout"]),
        (StatusCode::OK, &"oui".parse().unwrap())
    );
    assert!(headers.contains_key(header::CONTENT_SECURITY_POLICY));
    let foreign = Request::post("/corps").header("sec-fetch-site", "cross-site");
    let (status, headers, _) = call(&router, 1, foreign, "a").await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert!(!headers.contains_key("x-ajout"));
}
