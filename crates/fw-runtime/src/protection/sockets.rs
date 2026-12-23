//! Nombre de connexions durables.

use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use axum::http::{HeaderMap, header};

use super::Limits;
use crate::{Error, ErrorKind, Result};

/// Indique si la requête demande une connexion WebSocket.
pub(crate) fn is_socket(headers: &HeaderMap) -> bool {
    let upgrade = headers.get(header::UPGRADE);
    upgrade.is_some_and(|value| value.as_bytes().eq_ignore_ascii_case(b"websocket"))
}

/// Connexions ouvertes dans ce processus.
#[derive(Clone)]
pub(crate) struct Connections(Arc<Shared>);

struct Shared {
    maximum: u32,
    maximum_per_client: u32,
    interval: Duration,
    open: Mutex<HashMap<IpAddr, u32>>,
}

/// Place occupée jusqu'à la fermeture de la connexion.
pub(crate) struct Permit {
    connections: Connections,
    client: IpAddr,
}

impl Connections {
    pub(crate) fn new(limits: &Limits) -> Self {
        Self(Arc::new(Shared {
            maximum: limits.sockets,
            maximum_per_client: limits.sockets_per_client,
            interval: limits.socket_interval,
            open: Mutex::default(),
        }))
    }

    pub(crate) fn interval(&self) -> Duration {
        self.0.interval
    }

    pub(crate) fn open(&self, client: IpAddr) -> Result<Permit> {
        let mut open = self.0.open.lock().unwrap_or_else(PoisonError::into_inner);
        let total: u32 = open.values().sum();
        let count = open.get(&client).copied().unwrap_or_default();
        if total >= self.0.maximum || count >= self.0.maximum_per_client {
            return Err(Error::new(
                ErrorKind::TooManyRequests,
                "trop de connexions ouvertes",
            ));
        }
        open.insert(client, count + 1);
        Ok(Permit {
            connections: self.clone(),
            client,
        })
    }
}

impl Drop for Permit {
    fn drop(&mut self) {
        let open = self.connections.0.open.lock();
        let mut open = open.unwrap_or_else(PoisonError::into_inner);
        if let Some(count) = open.get_mut(&self.client) {
            *count -= 1;
            if *count == 0 {
                open.remove(&self.client);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limite_par_client_et_au_total() {
        let connections = Connections::new(&Limits {
            sockets: 3,
            sockets_per_client: 2,
            ..Limits::default()
        });
        let [ada, bob]: [IpAddr; 2] = [[10, 0, 0, 1].into(), [10, 0, 0, 2].into()];
        let first = connections.open(ada).unwrap();
        let _second = connections.open(ada).unwrap();
        assert!(connections.open(ada).is_err());
        let _third = connections.open(bob).unwrap();
        assert!(connections.open(bob).is_err());
        drop(first);
        assert!(connections.open(bob).is_ok());
    }
}
