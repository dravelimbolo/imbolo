//! Échanges chiffrés entre les processus d'une même application.
//!
//! Chaque processus présente un certificat à son nom. Il vérifie celui de
//! l'autre, dans les deux sens, avec la seule autorité de l'application.

use std::net::SocketAddr;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;
use std::{env, io};

use axum::serve::Listener;
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{Semaphore, mpsc};
use tokio::task::JoinSet;
use tokio_rustls::TlsAcceptor;
use tokio_rustls::rustls::client::verify_server_name;
use tokio_rustls::rustls::crypto::{CryptoProvider, aws_lc_rs};
use tokio_rustls::rustls::pki_types::pem::PemObject;
use tokio_rustls::rustls::pki_types::{CertificateDer, PrivateKeyDer, ServerName};
use tokio_rustls::rustls::server::{ParsedCertificate, WebPkiClientVerifier};
use tokio_rustls::rustls::version::TLS13;
use tokio_rustls::rustls::{ClientConfig, RootCertStore, ServerConfig};
use tokio_rustls::server::TlsStream;

/// Dossier contenant `certificat.pem`, `cle.pem` et `autorite.pem`.
pub const DIRECTORY_VARIABLE: &str = "FW_TLS_DIRECTORY";
/// Un client muet ne garde pas sa place plus longtemps.
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(5);
const MAXIMUM_HANDSHAKES: usize = 256;

/// Certificat de ce processus et autorité de l'application.
pub(crate) struct Identity {
    chain: Vec<CertificateDer<'static>>,
    key: PrivateKeyDer<'static>,
    roots: Arc<RootCertStore>,
    provider: Arc<CryptoProvider>,
}

impl Identity {
    pub fn from_env() -> io::Result<Self> {
        let directory = env::var_os(DIRECTORY_VARIABLE).ok_or_else(|| {
            io::Error::other(format!(
                "la variable {DIRECTORY_VARIABLE} est obligatoire : les échanges entre processus sont chiffrés"
            ))
        })?;
        Self::load(Path::new(&directory))
    }

    pub fn load(directory: &Path) -> io::Result<Self> {
        let failed = |name: &str, error: &dyn std::fmt::Display| {
            io::Error::other(format!("{} : {error}", directory.join(name).display()))
        };
        let read = |name: &str| {
            CertificateDer::pem_file_iter(directory.join(name))
                .and_then(Iterator::collect::<Result<Vec<_>, _>>)
                .map_err(|error| failed(name, &error))
        };
        let mut roots = RootCertStore::empty();
        for certificate in read("autorite.pem")? {
            let added = roots.add(certificate);
            added.map_err(|error| failed("autorite.pem", &error))?;
        }
        let key = PrivateKeyDer::from_pem_file(directory.join("cle.pem"));
        Ok(Self {
            chain: read("certificat.pem")?,
            key: key.map_err(|error| failed("cle.pem", &error))?,
            roots: Arc::new(roots),
            provider: Arc::new(aws_lc_rs::default_provider()),
        })
    }

    pub fn client(self) -> io::Result<ClientConfig> {
        ClientConfig::builder_with_provider(self.provider)
            .with_protocol_versions(&[&TLS13])
            .map_err(io::Error::other)?
            .with_root_certificates(self.roots)
            .with_client_auth_cert(self.chain, self.key)
            .map_err(io::Error::other)
    }

    fn server(self) -> io::Result<ServerConfig> {
        let verifier =
            WebPkiClientVerifier::builder_with_provider(self.roots, Arc::clone(&self.provider));
        ServerConfig::builder_with_provider(self.provider)
            .with_protocol_versions(&[&TLS13])
            .map_err(io::Error::other)?
            .with_client_cert_verifier(verifier.build().map_err(io::Error::other)?)
            .with_single_cert(self.chain, self.key)
            .map_err(io::Error::other)
    }
}

type Connection = (TlsStream<TcpStream>, SocketAddr);

/// Écoute réservée aux processus nommés.
pub(crate) struct TlsListener {
    address: SocketAddr,
    connections: mpsc::Receiver<Connection>,
    /// Arrêtée avec l'écoute.
    _accepting: JoinSet<()>,
}

impl TlsListener {
    pub fn new(
        listener: TcpListener,
        identity: Identity,
        callers: &[&'static str],
    ) -> io::Result<Self> {
        let address = listener.local_addr()?;
        let acceptor = TlsAcceptor::from(Arc::new(identity.server()?));
        let callers: io::Result<Vec<_>> = callers
            .iter()
            .map(|name| ServerName::try_from(*name).map_err(io::Error::other))
            .collect();
        let (sender, connections) = mpsc::channel(1);
        let mut accepting = JoinSet::new();
        accepting.spawn(accept(listener, acceptor, callers?.into(), sender));
        Ok(Self {
            address,
            connections,
            _accepting: accepting,
        })
    }
}

impl Listener for TlsListener {
    type Io = TlsStream<TcpStream>;
    type Addr = SocketAddr;

    async fn accept(&mut self) -> Connection {
        match self.connections.recv().await {
            Some(connection) => connection,
            None => std::future::pending().await,
        }
    }

    fn local_addr(&self) -> io::Result<SocketAddr> {
        Ok(self.address)
    }
}

/// Chaque négociation a sa tâche : un client lent ne retarde pas les autres.
async fn accept(
    mut listener: TcpListener,
    acceptor: TlsAcceptor,
    callers: Arc<[ServerName<'static>]>,
    sender: mpsc::Sender<Connection>,
) {
    let places = Arc::new(Semaphore::new(MAXIMUM_HANDSHAKES));
    while let Ok(place) = Arc::clone(&places).acquire_owned().await {
        let (stream, address) = Listener::accept(&mut listener).await;
        let (acceptor, callers, sender) = (acceptor.clone(), Arc::clone(&callers), sender.clone());
        tokio::spawn(async move {
            let accepted = tokio::time::timeout(HANDSHAKE_TIMEOUT, acceptor.accept(stream)).await;
            drop(place);
            match accepted {
                Ok(Ok(stream)) if is_allowed(&stream, &callers) => {
                    let _ = sender.send((stream, address)).await;
                }
                Ok(Ok(_)) => tracing::warn!("{address} : processus non autorisé"),
                Ok(Err(error)) => tracing::warn!("{address} : connexion refusée : {error}"),
                Err(_) => tracing::warn!("{address} : négociation trop longue"),
            }
        });
    }
}

/// L'autorité a déjà été vérifiée. Reste à savoir de quel processus il s'agit.
fn is_allowed(stream: &TlsStream<TcpStream>, callers: &[ServerName<'static>]) -> bool {
    let chain = stream.get_ref().1.peer_certificates();
    let certificate = chain.and_then(<[_]>::first);
    let certificate = certificate.and_then(|first| ParsedCertificate::try_from(first).ok());
    certificate.is_some_and(|certificate| {
        let mut callers = callers.iter();
        callers.any(|name| verify_server_name(&certificate, name).is_ok())
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use std::path::PathBuf;
    use std::sync::LazyLock;

    use axum::Router;
    use axum::routing::get;
    use tempfile::TempDir;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    use super::*;
    use crate::remote::client_builder;

    /// Deux processus d'une même application, joints par `127.0.0.1`.
    static CERTIFICATES: LazyLock<TempDir> = LazyLock::new(|| {
        let directory = tempfile::tempdir().unwrap();
        let names = ["application", "stock"];
        imbolo_certificates::issue(directory.path(), &names, &["127.0.0.1"]).unwrap();
        directory
    });

    fn directory(name: &str) -> PathBuf {
        CERTIFICATES.path().join(name)
    }

    pub fn identity(name: &str) -> Identity {
        Identity::load(&directory(name)).unwrap()
    }

    /// Sert ces routes au nom de `stock`, à l'application seulement.
    pub async fn start(router: Router) -> String {
        serve(router, identity("stock")).await
    }

    async fn serve(router: Router, identity: Identity) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let listener = TlsListener::new(listener, identity, &["application"]).unwrap();
        let url = format!("https://{}", listener.address);
        tokio::spawn(async move { axum::serve(listener, router).await });
        url
    }

    fn hello() -> Router {
        Router::new().route("/", get(|| async { "bonjour" }))
    }

    async fn is_accepted(client: reqwest::ClientBuilder, url: &str) -> bool {
        let sent = client.build().unwrap().get(url).send().await;
        sent.is_ok_and(|response| response.status().is_success())
    }

    #[tokio::test]
    async fn n_admet_que_les_processus_prevus() {
        let url = start(hello()).await;
        let known = |name| client_builder(identity(name)).unwrap();
        assert!(is_accepted(known("application"), &url).await);
        // Même autorité, mais `stock` n'est pas un appelant prévu.
        assert!(!is_accepted(known("stock"), &url).await);

        // Bon nom, mais une autre autorité.
        let other = tempfile::tempdir().unwrap();
        imbolo_certificates::issue(other.path(), &["application"], &[]).unwrap();
        let trusted = directory("application/autorite.pem");
        std::fs::copy(trusted, other.path().join("application/autorite.pem")).unwrap();
        let stranger = Identity::load(&other.path().join("application")).unwrap();
        assert!(!is_accepted(client_builder(stranger).unwrap(), &url).await);

        // Aucun certificat.
        let application = identity("application");
        let anonymous = ClientConfig::builder_with_provider(application.provider)
            .with_protocol_versions(&[&TLS13])
            .unwrap()
            .with_root_certificates(application.roots)
            .with_no_client_auth();
        let anonymous = reqwest::Client::builder().tls_backend_preconfigured(anonymous);
        assert!(!is_accepted(anonymous, &url).await);

        // Sans chiffrement.
        let address = url.trim_start_matches("https://");
        let mut clear = TcpStream::connect(address).await.unwrap();
        let request = b"GET / HTTP/1.0\r\n\r\n";
        clear.write_all(request).await.unwrap();
        let mut answer = Vec::new();
        let _ = clear.read_to_end(&mut answer).await;
        assert!(!answer.starts_with(b"HTTP"));
    }

    #[tokio::test]
    async fn refuse_un_service_qui_se_fait_passer_pour_un_autre() {
        let url = start(hello()).await;
        let address: SocketAddr = url.trim_start_matches("https://").parse().unwrap();
        for (name, expected) in [("stock", true), ("commandes", false)] {
            let client = client_builder(identity("application")).unwrap();
            let client = client.resolve(name, address);
            let url = format!("https://{name}:{}", address.port());
            assert_eq!(is_accepted(client, &url).await, expected, "{name}");
        }
    }

    #[tokio::test]
    async fn un_client_muet_ne_bloque_pas_les_autres() {
        let url = start(hello()).await;
        let address = url.trim_start_matches("https://");
        let mut silent = Vec::new();
        for _ in 0..5 {
            silent.push(TcpStream::connect(address).await.unwrap());
        }
        let client = client_builder(identity("application")).unwrap();
        let accepted = tokio::time::timeout(HANDSHAKE_TIMEOUT / 2, is_accepted(client, &url));
        assert!(accepted.await.unwrap());
    }

    #[test]
    fn explique_un_certificat_absent() {
        let directory = tempfile::tempdir().unwrap();
        let error = Identity::load(directory.path()).err().unwrap();
        assert!(error.to_string().contains("autorite.pem"), "{error}");
    }
}
