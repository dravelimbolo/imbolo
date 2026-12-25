//! Connexions acceptées, et délai laissé à un client muet.

use std::future::Future;
use std::io;
use std::net::SocketAddr;
use std::pin::pin;
use std::time::Duration;

use axum::extract::ConnectInfo;
use axum::serve::Listener;
use axum::{Extension, Router};
use hyper::server::conn::http1;
use hyper_util::rt::{TokioIo, TokioTimer};
use hyper_util::service::TowerToHyperService;
use tokio::sync::watch;
use tower::Layer;

use crate::protection::Door;

/// Sert chaque connexion jusqu'à la fin de `stop`, puis termine les réponses commencées.
///
/// `patience` borne l'attente des en-têtes et celle de la demande suivante : un client muet ne
/// garde pas sa connexion. Elle ne vise que les clients comptés par `door`. Un serveur frontal
/// connu et l'application réutilisent leurs connexions : les fermer ferait échouer la suivante.
pub(super) async fn run(
    mut listener: impl Listener<Addr = SocketAddr>,
    router: Router,
    door: Option<Door>,
    patience: Duration,
    stop: impl Future<Output = ()>,
) -> io::Result<()> {
    let mut stop = pin!(stop);
    let patient = http1::Builder::new();
    let mut hurried = http1::Builder::new();
    hurried
        .timer(TokioTimer::new())
        .header_read_timeout(patience);
    // Un receveur par connexion ouverte : leur disparition marque la fin.
    let (closing, _) = watch::channel(());
    loop {
        let (stream, address) = tokio::select! {
            accepted = listener.accept() => accepted,
            () = &mut stop => break,
        };
        let entered = door.as_ref().map(|door| door.enter(address.ip()));
        // Répondre à un refus coûterait plus que fermer.
        let Ok(place) = entered.transpose() else {
            continue;
        };
        let place = place.flatten();
        let builder = if place.is_some() { &hurried } else { &patient };
        let service = Extension(ConnectInfo(address)).layer(router.clone());
        let service = TowerToHyperService::new(service);
        let connection = builder.serve_connection(TokioIo::new(stream), service);
        let mut closed = closing.subscribe();
        tokio::spawn(async move {
            let _place = place;
            let mut connection = pin!(connection.with_upgrades());
            let ended = tokio::select! {
                ended = connection.as_mut() => ended,
                _ = closed.changed() => {
                    connection.as_mut().graceful_shutdown();
                    connection.await
                }
            };
            if let Err(error) = ended {
                tracing::debug!(%address, "connexion interrompue : {error}");
            }
        });
    }
    drop(listener);
    let _ = closing.send(());
    closing.closed().await;
    Ok(())
}

#[cfg(test)]
mod tests {
    use axum::routing::get;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::{TcpListener, TcpStream};
    use tokio::sync::oneshot;
    use tokio::time::timeout;

    use super::*;
    use crate::protection::Limits;

    const PATIENCE: Duration = Duration::from_millis(200);
    const LONG: Duration = Duration::from_secs(5);
    const REQUEST: &[u8] = b"GET / HTTP/1.1\r\nhost: a\r\n\r\n";

    /// Sert deux connexions au plus. La réponse prend 300 millisecondes.
    async fn start() -> (SocketAddr, oneshot::Sender<()>, tokio::task::JoinHandle<()>) {
        start_behind("").await
    }

    async fn start_behind(
        proxies: &str,
    ) -> (SocketAddr, oneshot::Sender<()>, tokio::task::JoinHandle<()>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let slow = get(|| async {
            tokio::time::sleep(Duration::from_millis(300)).await;
            "ok"
        });
        let limits = Limits {
            connections_per_client: 2,
            ..Limits::default()
        };
        let door = Door::behind(proxies, &limits).unwrap();
        let (stop, stopped) = oneshot::channel();
        let server = tokio::spawn(async move {
            let stopped = async { drop(stopped.await) };
            let router = Router::new().route("/", slow);
            run(listener, router, Some(door), PATIENCE, stopped)
                .await
                .unwrap();
        });
        (address, stop, server)
    }

    /// Tout ce que le serveur envoie avant de fermer.
    async fn read(stream: &mut TcpStream) -> String {
        let mut text = String::new();
        let read = timeout(LONG, stream.read_to_string(&mut text)).await;
        read.expect("connexion jamais fermée").unwrap_or_default();
        text
    }

    #[tokio::test]
    async fn ferme_la_connexion_d_un_client_muet() {
        let (address, _stop, _) = start().await;
        let mut silent = TcpStream::connect(address).await.unwrap();
        assert!(!read(&mut silent).await.contains("200"));
        let mut unfinished = TcpStream::connect(address).await.unwrap();
        unfinished
            .write_all(b"GET / HTTP/1.1\r\na: ")
            .await
            .unwrap();
        assert!(!read(&mut unfinished).await.contains("200"));
        // Une réponse plus lente que ce délai arrive entière.
        let mut honest = TcpStream::connect(address).await.unwrap();
        honest.write_all(REQUEST).await.unwrap();
        assert!(read(&mut honest).await.ends_with("ok"));
    }

    #[tokio::test]
    async fn garde_la_connexion_d_un_serveur_frontal() {
        let (address, _stop, _) = start_behind("127.0.0.1").await;
        // Plus que la limite d'une adresse, et inactives plus longtemps que le délai.
        let mut streams = Vec::new();
        for _ in 0..4 {
            streams.push(TcpStream::connect(address).await.unwrap());
        }
        for _ in 0..2 {
            tokio::time::sleep(PATIENCE * 2).await;
            for stream in &mut streams {
                stream.write_all(REQUEST).await.unwrap();
                let mut answer = vec![0; 512];
                let size = timeout(LONG, stream.read(&mut answer)).await;
                let size = size.unwrap().unwrap();
                let answer = String::from_utf8_lossy(&answer[..size]);
                assert!(answer.starts_with("HTTP/1.1 200"), "{answer}");
            }
        }
    }

    #[tokio::test]
    async fn borne_les_connexions_d_une_adresse() {
        let (address, _stop, _) = start().await;
        let mut first = TcpStream::connect(address).await.unwrap();
        let mut second = TcpStream::connect(address).await.unwrap();
        first.write_all(REQUEST).await.unwrap();
        second.write_all(REQUEST).await.unwrap();
        let mut third = TcpStream::connect(address).await.unwrap();
        let _ = third.write_all(REQUEST).await;
        assert_eq!(read(&mut third).await, "");
        assert!(read(&mut first).await.ends_with("ok"));
        assert!(read(&mut second).await.ends_with("ok"));
        // Les places rendues servent de nouveau.
        let mut fourth = TcpStream::connect(address).await.unwrap();
        fourth.write_all(REQUEST).await.unwrap();
        assert!(read(&mut fourth).await.ends_with("ok"));
    }

    #[tokio::test]
    async fn termine_les_reponses_avant_l_arret() {
        let (address, stop, server) = start().await;
        let mut stream = TcpStream::connect(address).await.unwrap();
        stream.write_all(REQUEST).await.unwrap();
        tokio::time::sleep(Duration::from_millis(50)).await;
        stop.send(()).unwrap();
        assert!(read(&mut stream).await.ends_with("ok"));
        timeout(LONG, server).await.unwrap().unwrap();
        assert!(TcpStream::connect(address).await.is_err());
    }
}
