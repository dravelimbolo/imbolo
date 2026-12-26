//! Nombre de connexions durables.

use std::net::IpAddr;
use std::time::Duration;

use axum::http::{HeaderMap, header};

use super::Limits;
use super::places::{Place, Places};
use crate::{Error, ErrorKind, Result};

/// Indique si la requête demande une connexion WebSocket.
pub(crate) fn is_socket(headers: &HeaderMap) -> bool {
    let upgrade = headers.get(header::UPGRADE);
    upgrade.is_some_and(|value| value.as_bytes().eq_ignore_ascii_case(b"websocket"))
}

/// Connexions ouvertes dans ce processus.
#[derive(Clone)]
pub(crate) struct Connections {
    places: Places,
    interval: Duration,
}

impl Connections {
    pub(crate) fn new(limits: &Limits) -> Self {
        Self {
            places: Places::new(limits.sockets, limits.sockets_per_client),
            interval: limits.socket_interval,
        }
    }

    pub(crate) fn interval(&self) -> Duration {
        self.interval
    }

    pub(crate) fn open(&self, client: IpAddr) -> Result<Place> {
        let place = self.places.take(client);
        place.ok_or_else(|| Error::new(ErrorKind::TooManyRequests, "trop de connexions ouvertes"))
    }
}
