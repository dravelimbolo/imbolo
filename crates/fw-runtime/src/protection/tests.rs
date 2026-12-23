use std::net::{IpAddr, Ipv4Addr, SocketAddr};

use axum::Extension;
use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::http::header;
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
    public(router, limits, None).unwrap()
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
