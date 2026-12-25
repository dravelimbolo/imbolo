//! Appels entre services.
//!
//! Deux usages : appeler le contrat d'un module distant, et relayer les URL
//! publiques d'un module extrait. Les échanges sont chiffrés, chaque processus
//! vérifie le certificat de l'autre, et les contrats exigent aussi un jeton.

use std::net::Ipv4Addr;
use std::sync::Arc;
use std::time::Duration;
use std::{env, io};

use crate::access::API_PREFIX;
use crate::event::{Envelope, Receipt, Subscriber};
use crate::protection::{CLIENT_HEADER, Client, Connections, Permit, RELAY_HEADER, is_socket};
use crate::tls::Identity;
pub use crate::token::Token;
use crate::{Error, ErrorKind, Result};
use axum::body::Bytes;
use axum::extract::{FromRequest, OriginalUri, Request, State};
use axum::http::{HeaderMap, HeaderName, HeaderValue, StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use axum::{Extension, Json, Router};
use hyper::upgrade::OnUpgrade;
use hyper_util::rt::TokioIo;
use reqwest::redirect::Policy;
use serde::Serialize;
use serde::de::DeserializeOwned;
use tokio::io::AsyncWriteExt;

const TIMEOUT: Duration = Duration::from_secs(10);
/// Temps laissé pour fermer proprement une connexion relayée.
const FAREWELL: Duration = Duration::from_secs(1);
/// En-têtes propres à une connexion, à ne pas relayer.
const CONNECTION_HEADERS: [HeaderName; 7] = [
    header::CONNECTION,
    header::TE,
    header::TRAILER,
    header::TRANSFER_ENCODING,
    header::UPGRADE,
    header::PROXY_AUTHENTICATE,
    header::PROXY_AUTHORIZATION,
];

/// Lit l'adresse d'un autre processus, toujours chiffrée.
fn service_url(variable: &str) -> io::Result<String> {
    let url = env::var(variable)
        .map_err(|_| io::Error::other(format!("la variable {variable} est obligatoire")))?;
    if url.starts_with("https://") {
        Ok(url)
    } else {
        Err(io::Error::other(format!(
            "{variable} doit commencer par https://"
        )))
    }
}

pub(crate) fn client_builder(identity: Identity) -> io::Result<reqwest::ClientBuilder> {
    Ok(reqwest::Client::builder()
        .tls_backend_preconfigured(identity.client()?)
        .https_only(true)
        .timeout(TIMEOUT)
        .redirect(Policy::none())
        .no_proxy())
}

fn http_client(identity: Identity) -> io::Result<reqwest::Client> {
    client_builder(identity)?.build().map_err(io::Error::other)
}

/// Protège les routes internes par le jeton.
pub fn protect(router: Router, token: Token) -> Router {
    router.layer(middleware::from_fn_with_state(token, check_token))
}

async fn check_token(State(token): State<Token>, request: Request, next: Next) -> Response {
    let received = request.headers().get(header::AUTHORIZATION);
    let received = received.and_then(|value| value.as_bytes().strip_prefix(b"Bearer "));
    if received.is_some_and(|value| token.matches(value)) {
        next.run(request).await
    } else {
        StatusCode::UNAUTHORIZED.into_response()
    }
}

/// Client du contrat d'un module distant.
#[derive(Clone)]
pub struct ContractClient {
    http: reqwest::Client,
    url: String,
    token: Token,
}

impl ContractClient {
    /// Lit l'adresse du service dans la variable indiquée.
    ///
    /// # Errors
    ///
    /// Renvoie une erreur si l'adresse ou le jeton manque.
    pub fn from_env(variable: &str) -> io::Result<Self> {
        Ok(Self {
            http: http_client(Identity::from_env()?)?,
            url: service_url(variable)?,
            token: Token::from_env()?,
        })
    }

    /// Appelle une opération et rend son résultat ou son erreur métier.
    ///
    /// # Errors
    ///
    /// Une panne de transport devient [`ErrorKind::Unavailable`].
    pub async fn call<T: DeserializeOwned>(
        &self,
        operation: &str,
        arguments: &(impl Serialize + Sync),
    ) -> Result<T> {
        let request = self
            .http
            .post(format!("{}/{operation}", self.url))
            .json(arguments);
        let response = request
            .bearer_auth(self.token.expose())
            .send()
            .await
            .map_err(unavailable)?;
        if response.status().is_success() {
            return response.json().await.map_err(unavailable);
        }
        Err(response.json::<Error>().await.unwrap_or_else(unavailable))
    }
}

/// Module abonné exécuté dans un autre processus.
struct RemoteSubscriber {
    client: ContractClient,
    operation: String,
}

impl Subscriber for RemoteSubscriber {
    fn receive<'a>(&'a self, envelope: &'a Envelope) -> Receipt<'a> {
        Box::pin(self.client.call(&self.operation, envelope))
    }
}

/// Chemin de réception. Aucun module ne peut porter ce nom : il commence par `_`.
fn events_path(module: &str) -> String {
    format!("_evenements/{module}")
}

/// Livre les événements à un module distant.
///
/// # Errors
///
/// Renvoie une erreur si l'adresse ou le jeton manque.
pub fn subscriber(module: &str, variable: &str) -> io::Result<Arc<dyn Subscriber>> {
    Ok(Arc::new(RemoteSubscriber {
        client: ContractClient::from_env(variable)?,
        operation: events_path(module),
    }))
}

/// Reçoit les événements destinés à un module. La route doit être protégée par [`protect`].
pub fn events(module: &str, subscriber: Arc<dyn Subscriber>) -> Router {
    Router::new()
        .route(&format!("/{}", events_path(module)), post(receive))
        .with_state(subscriber)
}

async fn receive(
    State(subscriber): State<Arc<dyn Subscriber>>,
    Json(envelope): Json<Envelope>,
) -> Result<Json<()>> {
    subscriber.receive(&envelope).await.map(Json)
}

/// La cause va au journal ; l'appelant ne voit aucun détail interne.
fn unavailable(error: impl std::fmt::Display) -> Error {
    tracing::error!("service distant : {error}");
    Error::new(
        ErrorKind::Unavailable,
        "un service nécessaire est momentanément indisponible",
    )
}

/// Service qui publie sa propre documentation.
#[derive(Clone)]
pub(crate) struct DocumentSource {
    http: reqwest::Client,
    url: String,
}

impl DocumentSource {
    pub(crate) fn from_env(variable: &str) -> io::Result<Self> {
        Ok(Self {
            http: http_client(Identity::from_env()?)?,
            url: service_url(variable)?,
        })
    }

    pub(crate) async fn fetch(&self, path: &str) -> Result<serde_json::Value> {
        let response = self.http.get(format!("{}{path}", self.url)).send().await;
        let response = response.and_then(reqwest::Response::error_for_status);
        response
            .map_err(unavailable)?
            .json()
            .await
            .map_err(unavailable)
    }
}

#[derive(Clone)]
struct Target {
    http: reqwest::Client,
    url: String,
    token: Token,
}

/// Relaie vers un service l'API et les pages de `module`, chemin public compris.
///
/// # Errors
///
/// Renvoie une erreur si l'adresse ou le jeton manque.
pub fn proxy(module: &str, variable: &str) -> io::Result<Router> {
    let target = Target {
        http: http_client(Identity::from_env()?)?,
        url: service_url(variable)?,
        token: Token::from_env()?,
    };
    let service = Router::new().fallback(forward).with_state(target);
    Ok(Router::new()
        .nest(&format!("{API_PREFIX}/{module}"), service.clone())
        .nest(&format!("/{module}"), service))
}

async fn forward(
    State(target): State<Target>,
    OriginalUri(uri): OriginalUri,
    client: Option<Extension<Client>>,
    connections: Option<Extension<Connections>>,
    mut request: Request,
) -> Result<Response> {
    let path = uri.path_and_query().map_or("/", |value| value.as_str());
    if leaves_module(uri.path()) {
        return Err(Error::new(ErrorKind::NotFound, "adresse inconnue"));
    }
    let method = request.method().clone();
    let mut headers = std::mem::take(request.headers_mut());
    let tunnel = if is_socket(&headers) {
        Some(Tunnel::prepare(&mut request, connections, client)?)
    } else {
        None
    };
    remove_connection_headers(&mut headers);
    headers.remove(header::HOST);
    headers.remove(header::CONTENT_LENGTH);
    let body = match Bytes::from_request(request, &()).await {
        Ok(body) => body,
        Err(rejection) => return Ok(rejection.into_response()),
    };
    let mut request = target.http.request(method, format!("{}{path}", target.url));
    if tunnel.is_some() {
        headers.insert(header::CONNECTION, HeaderValue::from_static("upgrade"));
        headers.insert(header::UPGRADE, HeaderValue::from_static("websocket"));
    }
    // Le service limite le débit du vrai client, pas celui de l'application.
    if let Some(Extension(Client(address))) = client {
        request = request.header(CLIENT_HEADER, address.to_string());
        request = request.header(RELAY_HEADER, target.token.expose());
    }
    let response = request
        .headers(headers)
        .body(body)
        .send()
        .await
        .map_err(unavailable)?;
    if let Some(tunnel) = tunnel
        && response.status() == StatusCode::SWITCHING_PROTOCOLS
    {
        return Ok(tunnel.open(response));
    }
    let status = response.status();
    let mut headers = response.headers().clone();
    remove_connection_headers(&mut headers);
    let body = response.bytes().await.map_err(unavailable)?;
    Ok((status, headers, body).into_response())
}

/// Vrai si l'adresse contient `.` ou `..`, même codé : le client HTTP la réécrirait, et la
/// requête sortirait des adresses confiées à ce service.
fn leaves_module(path: &str) -> bool {
    let path = path.to_ascii_lowercase().replace("%2e", ".");
    let mut segments = path.split(['/', '\\']);
    segments.any(|segment| matches!(segment, "." | ".."))
}

/// Connexion WebSocket relayée telle quelle : le service en vérifie le contenu.
struct Tunnel {
    client: OnUpgrade,
    permit: Permit,
}

impl Tunnel {
    fn prepare(
        request: &mut Request,
        connections: Option<Extension<Connections>>,
        client: Option<Extension<Client>>,
    ) -> Result<Self> {
        let upgrade = request.extensions_mut().remove::<OnUpgrade>();
        let (Some(upgrade), Some(Extension(connections))) = (upgrade, connections) else {
            return Err(Error::new(
                ErrorKind::Invalid,
                "connexion WebSocket impossible",
            ));
        };
        let client = client.map_or(Ipv4Addr::UNSPECIFIED.into(), |Extension(c)| c.network());
        Ok(Self {
            client: upgrade,
            permit: connections.open(client)?,
        })
    }

    fn open(self, response: reqwest::Response) -> Response {
        let (status, headers) = (response.status(), response.headers().clone());
        tokio::spawn(async move {
            let _permit = self.permit;
            let (Ok(client), Ok(mut service)) = (self.client.await, response.upgrade().await)
            else {
                tracing::warn!("connexion WebSocket relayée interrompue à l'ouverture");
                return;
            };
            let mut client = TokioIo::new(client);
            let (mut from_client, mut to_client) = tokio::io::split(&mut client);
            let (mut from_service, mut to_service) = tokio::io::split(&mut service);
            // Dès que l'un des deux part, l'autre côté se ferme aussi.
            let _ = tokio::select! {
                ended = tokio::io::copy(&mut from_client, &mut to_service) => ended,
                ended = tokio::io::copy(&mut from_service, &mut to_client) => ended,
            };
            let farewell = async { tokio::join!(to_client.shutdown(), to_service.shutdown()) };
            let _ = tokio::time::timeout(FAREWELL, farewell).await;
        });
        (status, headers).into_response()
    }
}

fn remove_connection_headers(headers: &mut HeaderMap) {
    let listed: Vec<HeaderName> = headers
        .get_all(header::CONNECTION)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(','))
        .filter_map(|name| name.trim().parse().ok())
        .collect();
    for name in listed.iter().chain(&CONNECTION_HEADERS) {
        headers.remove(name);
    }
}

#[cfg(test)]
mod tests {
    use axum::http::Method;
    use axum::response::AppendHeaders;
    use axum::routing::any;

    use super::*;
    use crate::tls::tests::{identity, start};

    const SECRET: &str = "0123456789abcdef0123456789abcdef";

    #[test]
    fn ne_sort_pas_des_adresses_du_module() {
        for path in ["/a/../b", "/a/%2e%2E/b", "/a/.%2e", "/a/./b", "/a/x\\..\\b"] {
            assert!(leaves_module(path), "{path}");
        }
        for path in ["/a/b", "/a/v1.2", "/a/...", "/a/%2e%2eb"] {
            assert!(!leaves_module(path), "{path}");
        }
    }

    fn http() -> reqwest::Client {
        http_client(identity("application")).unwrap()
    }

    fn client(url: String, secret: &str) -> ContractClient {
        ContractClient {
            http: http(),
            url,
            token: Token::new(secret).unwrap(),
        }
    }

    fn operations() -> Router {
        let double = |Json((value,)): Json<(u32,)>| async move { Json(value * 2) };
        let refuse = || async { Error::new(ErrorKind::Conflict, "refus métier") };
        let router = Router::new()
            .route("/double", post(double))
            .route("/refus", post(refuse));
        protect(router, Token::new(SECRET).unwrap())
    }

    #[tokio::test]
    async fn transporte_les_resultats_et_les_erreurs_metier() {
        let client = client(start(operations()).await, SECRET);
        assert_eq!(client.call::<u32>("double", &(21,)).await, Ok(42));
        let refused = client.call::<u32>("refus", &()).await;
        assert_eq!(
            refused,
            Err(Error::new(ErrorKind::Conflict, "refus métier"))
        );
    }

    #[tokio::test]
    async fn refuse_un_jeton_absent_ou_faux() {
        let url = start(operations()).await;
        let wrong = client(url.clone(), &SECRET.replace('0', "1"));
        let refused = wrong.call::<u32>("double", &(1,)).await.unwrap_err();
        assert_eq!(refused.kind, ErrorKind::Unavailable);
        let response = http().post(format!("{url}/double")).send().await.unwrap();
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
        assert!(Token::new("court").is_err());
    }

    #[tokio::test]
    async fn signale_un_service_arrete() {
        let client = client("https://127.0.0.1:1".to_owned(), SECRET);
        assert_eq!(
            client.call::<u32>("x", &()).await.unwrap_err().kind,
            ErrorKind::Unavailable
        );
    }

    /// Refuse l'événement « refus », accepte les autres.
    struct Picky;

    impl Subscriber for Picky {
        fn receive<'a>(&'a self, envelope: &'a Envelope) -> Receipt<'a> {
            Box::pin(async move {
                if envelope.name == "refus" {
                    return Err(Error::new(ErrorKind::Conflict, "refus métier"));
                }
                assert_eq!((&*envelope.id, &*envelope.payload), ("1", "{\"a\":\"é\"}"));
                Ok(())
            })
        }
    }

    /// Un refus reste un refus et une panne reste une panne : la reprise en dépend.
    #[tokio::test]
    async fn livre_les_evenements_a_un_module_distant() {
        let router = protect(
            events("stock", Arc::new(Picky)),
            Token::new(SECRET).unwrap(),
        );
        let url = start(router).await;
        let send = async |url: &str, secret: &str, name: &str| {
            let remote = RemoteSubscriber {
                client: client(url.to_owned(), secret),
                operation: events_path("stock"),
            };
            let envelope = Envelope {
                id: "1".to_owned(),
                name: name.to_owned(),
                payload: "{\"a\":\"é\"}".to_owned(),
            };
            remote.receive(&envelope).await.map_err(|error| error.kind)
        };
        assert_eq!(send(&url, SECRET, "accepté").await, Ok(()));
        assert_eq!(send(&url, SECRET, "refus").await, Err(ErrorKind::Conflict));
        let wrong = SECRET.replace('0', "1");
        let expected = Err(ErrorKind::Unavailable);
        assert_eq!(send(&url, &wrong, "accepté").await, expected);
        assert_eq!(
            send("https://127.0.0.1:1", SECRET, "accepté").await,
            expected
        );
    }

    #[tokio::test]
    async fn relaie_la_requete_sans_la_modifier() {
        let echo = |method: Method,
                    OriginalUri(uri): OriginalUri,
                    headers: HeaderMap,
                    body: String| async move {
            let kept = headers.contains_key("x-client") && !headers.contains_key("x-saut");
            (
                StatusCode::IM_A_TEAPOT,
                [("x-service", "oui")],
                format!("{method} {uri} {body} {kept}"),
            )
        };
        let url = start(Router::new().fallback(any(echo))).await;
        let target = Target {
            http: http(),
            url,
            token: Token::new(SECRET).unwrap(),
        };
        let front = Router::new().nest("/m", Router::new().fallback(forward).with_state(target));
        let url = start(front).await;
        for path in ["/m", "/m/a%2Fb?x=1&y=%20"] {
            let request = http().put(format!("{url}{path}")).body("corps");
            let request = request.header("x-client", "1").header("x-saut", "1");
            let response = request.header("connection", "x-saut").send().await.unwrap();
            assert_eq!(response.status(), StatusCode::IM_A_TEAPOT);
            assert_eq!(response.headers()["x-service"], "oui");
            assert_eq!(
                response.text().await.unwrap(),
                format!("PUT {path} corps true")
            );
        }
    }

    /// La connexion externe répond par une redirection et plusieurs cookies.
    #[tokio::test]
    async fn rend_les_redirections_et_tous_les_cookies() {
        let leave = || async {
            let cookies = [(header::SET_COOKIE, "a=1"), (header::SET_COOKIE, "b=2")];
            let location = [(header::LOCATION, "http://127.0.0.1:1/ailleurs")];
            (StatusCode::SEE_OTHER, location, AppendHeaders(cookies))
        };
        let target = Target {
            http: http(),
            url: start(Router::new().fallback(any(leave))).await,
            token: Token::new(SECRET).unwrap(),
        };
        let url = start(Router::new().fallback(forward).with_state(target)).await;
        let response = http().get(url).send().await.unwrap();
        assert_eq!(response.status(), StatusCode::SEE_OTHER);
        let headers = response.headers();
        assert_eq!(headers[header::LOCATION], "http://127.0.0.1:1/ailleurs");
        let cookies: Vec<_> = headers.get_all(header::SET_COOKIE).iter().collect();
        assert_eq!(cookies, ["a=1", "b=2"]);
    }

    #[tokio::test]
    async fn transmet_le_client_avec_une_preuve() {
        let echo = |headers: HeaderMap| async move {
            let text = |name| headers.get(name).map_or("", |v| v.to_str().unwrap());
            format!("{} {}", text(CLIENT_HEADER), text(RELAY_HEADER) == SECRET)
        };
        let url = start(Router::new().fallback(any(echo))).await;
        let target = Target {
            http: http(),
            url,
            token: Token::new(SECRET).unwrap(),
        };
        let client = Client([1, 2, 3, 4].into());
        let front = Router::new().fallback(forward).with_state(target);
        let url = start(front.layer(Extension(client))).await;
        let response = http().get(url).send().await.unwrap();
        assert_eq!(response.text().await.unwrap(), "1.2.3.4 true");
    }

    /// Contenu trop grand sans taille annoncée : la réponse du relais reste un 413.
    #[tokio::test]
    async fn signale_un_contenu_trop_grand() {
        let target = Target {
            http: http(),
            url: start(Router::new().fallback(any(|| async { "reçu" }))).await,
            token: Token::new(SECRET).unwrap(),
        };
        let front = Router::new().fallback(forward).with_state(target);
        let front = front.layer(tower_http::limit::RequestBodyLimitLayer::new(10));
        let url = start(front).await;
        let send = async |chunks: usize| {
            let pieces = (0..chunks).map(|_| Ok::<_, io::Error>("12345678"));
            let body = reqwest::Body::wrap_stream(futures_util::stream::iter(pieces));
            http().post(&url).body(body).send().await.unwrap().status()
        };
        assert_eq!(send(1).await, StatusCode::OK);
        assert_eq!(send(2).await, StatusCode::PAYLOAD_TOO_LARGE);
    }

    /// Les deux processus appliquent la même limite, plus grande pour un fichier.
    #[tokio::test]
    async fn relaie_un_fichier_de_trois_mebioctets() {
        let limits = crate::protection::Limits::default();
        let protect = |router| crate::protection::internal(router, &limits);
        let size = |body: Bytes| async move { body.len().to_string() };
        let target = Target {
            http: http(),
            url: start(protect(Router::new().fallback(size))).await,
            token: Token::new(SECRET).unwrap(),
        };
        let url = start(protect(Router::new().fallback(forward).with_state(target))).await;
        let send = async |media_type: &str, mebibytes: usize| {
            let request = http().put(&url).header(header::CONTENT_TYPE, media_type);
            let request = request.body(vec![0_u8; mebibytes * 1024 * 1024]);
            request.send().await.unwrap()
        };
        let sent = send("application/octet-stream", 3).await;
        assert_eq!(sent.text().await.unwrap(), "3145728");
        assert_eq!(send("application/octet-stream", 6).await.status(), 413);
        assert_eq!(send("application/json", 3).await.status(), 413);
    }

    mod sockets {
        use std::net::SocketAddr;
        use std::sync::atomic::{AtomicBool, Ordering};

        use super::*;
        use crate::socket::tests::{
            Browser, ask, end, enter, guard, limits, open, routes, serve, wait_for_place,
        };

        const HTTP_TIMEOUT: Duration = Duration::from_millis(300);

        /// Une application qui relaie tout vers un service extrait.
        async fn relay() -> (SocketAddr, Arc<AtomicBool>) {
            let is_open = Arc::new(AtomicBool::new(true));
            let service = routes(&crate::socket::Hub::new()).into_router(guard(&is_open));
            let service = service.layer(Extension(Connections::new(&limits())));
            let http = client_builder(identity("application")).unwrap();
            let target = Target {
                http: http.timeout(HTTP_TIMEOUT).build().unwrap(),
                url: start(service).await,
                token: Token::new(SECRET).unwrap(),
            };
            let front = Router::new().fallback(forward).with_state(target);
            (serve(front).await, is_open)
        }

        #[tokio::test]
        async fn verifie_l_origine_et_les_droits() {
            let (address, _) = relay().await;
            let site = format!("http://{address}");
            let refused = async |role: &str, site: &str| {
                let opened = open(address, "/echo", role, site).await;
                opened.err().map(|status| status.as_u16())
            };
            assert_eq!(refused("membre", "https://mechant.fr").await, Some(403));
            assert_eq!(refused("", &site).await, Some(401));
            assert_eq!(refused("invite", &site).await, Some(403));
        }

        #[tokio::test]
        async fn dure_plus_longtemps_qu_une_requete() {
            let (address, is_open) = relay().await;
            let mut browser = enter(address, "/echo").await;
            let quiet = tokio::time::timeout(HTTP_TIMEOUT * 2, end(&mut browser)).await;
            assert!(quiet.is_err());
            assert_eq!(ask(&mut browser, "21").await, "\"42\"");
            is_open.store(false, Ordering::SeqCst);
            assert_eq!(end(&mut browser).await, Some(1008));
        }

        #[tokio::test]
        async fn rend_la_place_quel_que_soit_le_cote_qui_part() {
            let (address, _) = relay().await;
            let fill = async |path: &str| -> [Browser; 2] {
                [enter(address, path).await, enter(address, path).await]
            };
            drop(fill("/echo").await);
            wait_for_place(address).await;
            // Le service part, le navigateur garde sa connexion sans rien faire.
            tokio::time::sleep(HTTP_TIMEOUT).await;
            let _kept = fill("/bref").await;
            wait_for_place(address).await;
        }
    }
}
