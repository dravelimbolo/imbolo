//! Limites de taille, de durée et de débit.

use std::net::{IpAddr, Ipv6Addr};
use std::num::NonZeroU32;
use std::str::FromStr;
use std::sync::Arc;
use std::time::Duration;
use std::{env, io};

use axum::Extension;
use axum::body::Body;
use axum::extract::{Request, State};
use axum::http::{HeaderValue, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use governor::{DefaultKeyedRateLimiter, Quota, RateLimiter};
use http_body_util::Limited;

use super::Client;
use super::places::Places;
use crate::{Error, ErrorKind};

/// Limites appliquées à chaque requête.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// Taille maximale reçue, en octets.
    pub body: usize,
    /// Taille maximale d'un envoi de fichier, en octets.
    pub file: usize,
    /// Durée maximale de traitement.
    pub duration: Duration,
    /// Requêtes par seconde et par client. Zéro désactive cette limite.
    pub requests_per_second: u32,
    /// Requêtes traitées ensemble.
    pub requests: u32,
    /// Requêtes d'un client traitées ensemble.
    pub requests_per_client: u32,
    /// Connexions ouvertes ensemble par une adresse.
    pub connections_per_client: u32,
    /// Attente maximale des en-têtes, et de la demande suivante sur une connexion.
    pub patience: Duration,
    /// Connexions WebSocket ouvertes ensemble.
    pub sockets: u32,
    /// Connexions WebSocket ouvertes ensemble par un client.
    pub sockets_per_client: u32,
    /// Délai entre deux vérifications d'une connexion WebSocket.
    pub socket_interval: Duration,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            body: 1024 * 1024,
            file: 5 * 1024 * 1024,
            duration: Duration::from_secs(30),
            requests_per_second: 50,
            requests: 1000,
            requests_per_client: 100,
            connections_per_client: 500,
            // Plus long que l'attente des serveurs frontaux courants : eux ferment les premiers.
            patience: Duration::from_secs(75),
            sockets: 1000,
            sockets_per_client: 20,
            socket_interval: Duration::from_secs(30),
        }
    }
}

impl Limits {
    /// Lit `FW_BODY_LIMIT`, `FW_FILE_LIMIT`, `FW_TIMEOUT`, `FW_RATE_LIMIT`, `FW_REQUEST_LIMIT`,
    /// `FW_REQUEST_LIMIT_PER_CLIENT`, `FW_CONNECTION_LIMIT_PER_CLIENT`, `FW_HEADER_TIMEOUT`,
    /// `FW_SOCKET_LIMIT`, `FW_SOCKET_LIMIT_PER_CLIENT` et `FW_SOCKET_INTERVAL`.
    ///
    /// # Errors
    ///
    /// Renvoie une erreur si une valeur n'est pas un nombre entier.
    pub fn from_env() -> io::Result<Self> {
        let default = Self::default();
        Ok(Self {
            body: number("FW_BODY_LIMIT", default.body)?,
            file: number("FW_FILE_LIMIT", default.file)?,
            duration: Duration::from_secs(number("FW_TIMEOUT", default.duration.as_secs())?),
            requests_per_second: number("FW_RATE_LIMIT", default.requests_per_second)?,
            requests: number("FW_REQUEST_LIMIT", default.requests)?,
            requests_per_client: number(
                "FW_REQUEST_LIMIT_PER_CLIENT",
                default.requests_per_client,
            )?,
            connections_per_client: number(
                "FW_CONNECTION_LIMIT_PER_CLIENT",
                default.connections_per_client,
            )?,
            patience: Duration::from_secs(
                number("FW_HEADER_TIMEOUT", default.patience.as_secs())?.max(1),
            ),
            sockets: number("FW_SOCKET_LIMIT", default.sockets)?,
            sockets_per_client: number("FW_SOCKET_LIMIT_PER_CLIENT", default.sockets_per_client)?,
            socket_interval: Duration::from_secs(
                number("FW_SOCKET_INTERVAL", default.socket_interval.as_secs())?.max(1),
            ),
        })
    }
}

/// Types sous lesquels un fichier est envoyé. Les autres demandes gardent la limite commune.
const FILE_TYPES: [&str; 2] = ["application/octet-stream", "multipart/form-data"];

/// Borne la taille reçue, qu'elle soit annoncée ou non.
///
/// L'application relaie les demandes d'un service sans connaître ses routes : la limite
/// ne peut dépendre que du type envoyé.
pub(super) async fn check_size(
    State(limits): State<Limits>,
    request: Request,
    next: Next,
) -> Response {
    let headers = request.headers();
    let text = |name| headers.get(name).and_then(|value| value.to_str().ok());
    let media_type = text(header::CONTENT_TYPE).and_then(|value| value.split(';').next());
    let is_file = media_type.is_some_and(|value| {
        let mut types = FILE_TYPES.iter();
        types.any(|name| name.eq_ignore_ascii_case(value.trim()))
    });
    let limit = if is_file { limits.file } else { limits.body };
    let announced = text(header::CONTENT_LENGTH).and_then(|value| value.parse::<usize>().ok());
    if announced.is_some_and(|size| size > limit) {
        return Error::too_large().into_response();
    }
    let request = request.map(|body| Body::new(Limited::new(body, limit)));
    next.run(request).await
}

fn number<T: FromStr>(variable: &str, default: T) -> io::Result<T> {
    match env::var(variable) {
        Ok(text) => text
            .parse()
            .map_err(|_| io::Error::other(format!("{variable} : nombre entier attendu"))),
        Err(_) => Ok(default),
    }
}

/// Débit autorisé par client. Une pointe d'une seconde double la limite.
#[derive(Clone)]
pub(super) struct Rate(Arc<DefaultKeyedRateLimiter<IpAddr>>);

impl Rate {
    pub(super) fn new(per_second: u32) -> Option<Self> {
        let limit = NonZeroU32::new(per_second)?;
        let quota = Quota::per_second(limit).allow_burst(limit.saturating_add(per_second));
        Some(Self(Arc::new(RateLimiter::keyed(quota))))
    }

    /// Libère la mémoire des clients partis, tant que l'application tourne.
    pub(super) fn forget_idle_clients(&self) {
        let limiter = Arc::downgrade(&self.0);
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(Duration::from_mins(1)).await;
                let Some(limiter) = limiter.upgrade() else {
                    return;
                };
                limiter.retain_recent();
                limiter.shrink_to_fit();
            }
        });
    }
}

impl Client {
    /// Adresse qui sert à compter les requêtes d'un client.
    ///
    /// Un abonné IPv6 dispose d'un réseau /64 entier : il compte pour un seul client.
    #[must_use]
    pub fn network(self) -> IpAddr {
        match self.0 {
            IpAddr::V4(_) => self.0,
            IpAddr::V6(address) => Ipv6Addr::from_bits(address.to_bits() >> 64 << 64).into(),
        }
    }
}

pub(super) async fn check_rate(
    State(Rate(limiter)): State<Rate>,
    Extension(client): Extension<Client>,
    request: Request,
    next: Next,
) -> Response {
    if limiter.check_key(&client.network()).is_ok() {
        return next.run(request).await;
    }
    let mut response = Error::new(
        ErrorKind::TooManyRequests,
        "trop de requêtes, réessayer plus tard",
    )
    .into_response();
    let headers = response.headers_mut();
    headers.insert(header::RETRY_AFTER, HeaderValue::from_static("1"));
    response
}

/// Refuse aussitôt au lieu de faire attendre : une file sans fin épuiserait la mémoire.
pub(super) async fn check_places(
    State(places): State<Places>,
    Extension(client): Extension<Client>,
    request: Request,
    next: Next,
) -> Response {
    let Some(_place) = places.take(client.network()) else {
        let busy = Error::new(ErrorKind::Unavailable, "trop de demandes en cours");
        let mut response = busy.into_response();
        let headers = response.headers_mut();
        headers.insert(header::RETRY_AFTER, HeaderValue::from_static("1"));
        return response;
    };
    next.run(request).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn regroupe_les_adresses_d_un_abonne() {
        let parse = |text: &str| Client(text.parse().unwrap()).network();
        assert_eq!(parse("2001:db8::1"), parse("2001:db8::ffff:1"));
        assert_ne!(parse("2001:db8::1"), parse("2001:db8:0:1::1"));
        assert_ne!(parse("1.1.1.1"), parse("1.1.1.2"));
    }
}
