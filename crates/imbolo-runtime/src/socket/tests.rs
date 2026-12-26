use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use axum::Router;
use axum::http::StatusCode;
use futures_util::{SinkExt, StreamExt};
use tokio::net::{TcpListener, TcpStream};
use tokio_tungstenite::tungstenite::{self, Message as Frame, client::IntoClientRequest};
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async};

use super::*;
use crate::access::{Identity, Routes};
use crate::protection::{self, Limits};

pub(crate) type Browser = WebSocketStream<MaybeTlsStream<TcpStream>>;

const PATIENCE: Duration = Duration::from_secs(5);

pub(crate) fn limits() -> Limits {
    Limits {
        requests_per_second: 0,
        sockets_per_client: 2,
        socket_interval: Duration::from_millis(100),
        ..Limits::default()
    }
}

/// Session du compte 7, tant que `is_open` est vrai. Le jeton est aussi le rôle.
pub(crate) fn guard(is_open: &Arc<AtomicBool>) -> Guard {
    let is_open = Arc::clone(is_open);
    Guard::new(move |token| {
        let is_open = is_open.load(Ordering::SeqCst);
        async move {
            if is_open {
                let roles = vec![token];
                Ok(Identity {
                    id: 7,
                    roles,
                    permissions: Vec::new(),
                })
            } else {
                Err(Error::new(ErrorKind::Unauthenticated, "session fermée"))
            }
        }
    })
}

async fn echo(mut socket: Socket) {
    while let Some(message) = socket.receive::<u32>().await {
        let answer = message.map_or_else(|error| error.message, |number| (number * 2).to_string());
        if socket.send(&answer).await.is_err() {
            return;
        }
    }
}

pub(crate) fn routes(hub: &Hub<String>) -> Routes {
    let hub = hub.clone();
    let follow = async move |me: Identity, upgrade: Upgrade| {
        let hub = hub.clone();
        upgrade.run(move |socket| hub.follow(me.id, socket))
    };
    let member = Access::Role("membre");
    Routes::new()
        .socket("/echo", member, async |upgrade: Upgrade| upgrade.run(echo))
        .socket("/flux", member, follow)
        .socket("/sourd", member, async |upgrade: Upgrade| {
            // Garde la connexion sans jamais la lire.
            upgrade.run(async |socket| {
                std::future::pending::<()>().await;
                drop(socket);
            })
        })
        .socket("/bref", member, async |upgrade: Upgrade| {
            upgrade.run(async |_| ())
        })
}

pub(crate) async fn serve(router: Router) -> SocketAddr {
    let router = protection::public(router, &limits(), None, None).unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let service = router.into_make_service_with_connect_info::<SocketAddr>();
    tokio::spawn(async move { axum::serve(listener, service).await });
    address
}

/// Ouvre une connexion comme un navigateur, ou rend le statut du refus.
pub(crate) async fn open(
    address: SocketAddr,
    path: &str,
    role: &str,
    site: &str,
) -> std::result::Result<Browser, StatusCode> {
    let mut request = format!("ws://{address}{path}")
        .into_client_request()
        .unwrap();
    let headers = request.headers_mut();
    let cookie = format!("__Host-session={role}");
    headers.insert("cookie", cookie.parse().unwrap());
    headers.insert("origin", site.parse().unwrap());
    match connect_async(request).await {
        Ok((browser, _)) => Ok(browser),
        Err(tungstenite::Error::Http(response)) => Err(response.status()),
        Err(error) => panic!("{error}"),
    }
}

pub(crate) async fn enter(address: SocketAddr, path: &str) -> Browser {
    let site = format!("http://{address}");
    open(address, path, "membre", &site).await.unwrap()
}

/// Lit jusqu'à la fermeture et rend son code.
pub(crate) async fn end(browser: &mut Browser) -> Option<u16> {
    let read = async {
        loop {
            match browser.next().await {
                Some(Ok(Frame::Close(frame))) => return frame.map(|frame| frame.code.into()),
                Some(Ok(_)) => {}
                Some(Err(_)) | None => return None,
            }
        }
    };
    let ended = tokio::time::timeout(PATIENCE, read).await;
    ended.expect("la connexion devait se fermer")
}

pub(crate) async fn ask(browser: &mut Browser, text: &str) -> String {
    browser.send(Frame::text(text)).await.unwrap();
    text_of(browser).await
}

pub(crate) async fn text_of(browser: &mut Browser) -> String {
    let read = async {
        loop {
            if let Frame::Text(text) = browser.next().await.unwrap().unwrap() {
                return text.to_string();
            }
        }
    };
    tokio::time::timeout(PATIENCE, read).await.unwrap()
}

async fn start() -> (SocketAddr, Hub<String>, Arc<AtomicBool>) {
    let (hub, is_open) = (Hub::new(), Arc::new(AtomicBool::new(true)));
    let router = routes(&hub).into_router(guard(&is_open));
    (serve(router).await, hub, is_open)
}

/// Attend qu'une place se libère : la fermeture est connue du serveur après un court délai.
pub(crate) async fn wait_for_place(address: SocketAddr) {
    let site = format!("http://{address}");
    let retry = async {
        while open(address, "/echo", "membre", &site).await.is_err() {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    };
    let freed = tokio::time::timeout(PATIENCE, retry).await;
    freed.expect("la place devait être rendue");
}

#[tokio::test]
async fn refuse_avant_d_ouvrir() {
    let (address, _, _) = start().await;
    let site = format!("http://{address}");
    let refused = async |role: &str, site: &str| {
        let opened = open(address, "/echo", role, site).await;
        opened.err().map(|status| status.as_u16())
    };
    assert_eq!(refused("membre", "https://mechant.fr").await, Some(403));
    assert_eq!(refused("", &site).await, Some(401));
    assert_eq!(refused("invite", &site).await, Some(403));
    assert_eq!(refused("membre", &site).await, None);
}

#[tokio::test]
async fn echange_et_signale_un_message_incorrect() {
    let (address, _, _) = start().await;
    let mut browser = enter(address, "/echo").await;
    assert_eq!(ask(&mut browser, "21").await, "\"42\"");
    assert_eq!(ask(&mut browser, "{").await, "\"message incorrect\"");
    assert_eq!(ask(&mut browser, "1").await, "\"2\"");
    browser.send(Frame::binary(vec![1])).await.unwrap();
    assert_eq!(end(&mut browser).await, Some(close_code::UNSUPPORTED));
}

#[tokio::test]
async fn limite_les_connexions_et_la_taille() {
    let (address, _, _) = start().await;
    let site = format!("http://{address}");
    let mut first = enter(address, "/echo").await;
    let _second = enter(address, "/echo").await;
    let third = open(address, "/echo", "membre", &site).await;
    assert_eq!(third.err(), Some(StatusCode::TOO_MANY_REQUESTS));

    let huge = Frame::text("1".repeat(MESSAGE_LIMIT + 1));
    // Le serveur peut couper avant la fin de l'envoi.
    let _ = first.send(huge).await;
    end(&mut first).await;
    wait_for_place(address).await;
}

#[tokio::test]
async fn diffuse_a_la_bonne_personne() {
    let (address, hub, _) = start().await;
    let mut browser = enter(address, "/flux").await;
    while hub.0.receiver_count() == 0 {
        tokio::task::yield_now().await;
    }
    hub.publish(Some(8), "secret".to_owned());
    hub.publish(Some(7), "pour moi".to_owned());
    hub.publish(None, "pour tous".to_owned());
    assert_eq!(text_of(&mut browser).await, "\"pour moi\"");
    assert_eq!(text_of(&mut browser).await, "\"pour tous\"");
}

/// La connexion reste ouverte tant que la session l'est.
#[tokio::test]
async fn une_session_fermee_coupe_une_connexion_calme() {
    let (address, _, is_open) = start().await;
    let mut browser = enter(address, "/echo").await;
    let quiet = tokio::time::timeout(Duration::from_millis(500), end(&mut browser)).await;
    assert!(quiet.is_err());
    is_open.store(false, Ordering::SeqCst);
    assert_eq!(end(&mut browser).await, Some(close_code::POLICY));
}

/// Le module `auth` injoignable : le navigateur doit pouvoir revenir ensuite.
#[tokio::test]
async fn invite_a_revenir_si_les_droits_ne_sont_pas_verifiables() {
    let is_reachable = Arc::new(AtomicBool::new(true));
    let state = Arc::clone(&is_reachable);
    let guard = Guard::new(move |token| {
        let is_reachable = state.load(Ordering::SeqCst);
        async move {
            let roles = vec![token];
            let identity = is_reachable.then_some(Identity {
                id: 7,
                roles,
                permissions: Vec::new(),
            });
            identity.ok_or_else(|| Error::new(ErrorKind::Unavailable, "arrêté"))
        }
    });
    let address = serve(routes(&Hub::new()).into_router(guard)).await;
    let mut browser = enter(address, "/echo").await;
    is_reachable.store(false, Ordering::SeqCst);
    assert_eq!(end(&mut browser).await, Some(close_code::AGAIN));
}

#[tokio::test]
async fn une_session_fermee_coupe_un_client_qui_inonde() {
    let (address, _, is_open) = start().await;
    let (mut sender, mut receiver) = enter(address, "/flux").await.split();
    is_open.store(false, Ordering::SeqCst);
    // Assez souvent pour occuper la lecture, sans atteindre la limite de trames.
    let flood = async {
        while sender.send(Frame::Ping(Vec::new().into())).await.is_ok() {
            tokio::time::sleep(Duration::from_millis(2)).await;
        }
    };
    let read = async { while receiver.next().await.is_some_and(|frame| frame.is_ok()) {} };
    let both = async { tokio::join!(flood, read) };
    assert!(tokio::time::timeout(PATIENCE, both).await.is_ok());
}

#[tokio::test]
async fn une_session_fermee_coupe_un_flux_continu() {
    let (address, hub, is_open) = start().await;
    let mut browser = enter(address, "/flux").await;
    let busy = tokio::spawn(async move {
        loop {
            hub.publish(None, "encore".to_owned());
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
    });
    text_of(&mut browser).await;
    is_open.store(false, Ordering::SeqCst);
    assert_eq!(end(&mut browser).await, Some(close_code::POLICY));
    busy.abort();
}

#[tokio::test]
async fn une_session_fermee_coupe_une_route_qui_n_ecoute_pas() {
    let (address, _, is_open) = start().await;
    let mut browser = enter(address, "/sourd").await;
    is_open.store(false, Ordering::SeqCst);
    end(&mut browser).await;
}

/// Un client qui ne répond plus libère sa place.
#[tokio::test]
async fn oublie_un_client_muet() {
    let (address, _, _) = start().await;
    // Jamais lues, ces connexions ne répondent pas aux vérifications.
    let _first = enter(address, "/echo").await;
    let _second = enter(address, "/echo").await;
    wait_for_place(address).await;
}
