//! Adresse réelle du client, y compris derrière un relais.

use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use std::{env, io};

use axum::extract::{ConnectInfo, Request, State};
use axum::http::{HeaderMap, HeaderName};
use axum::middleware::Next;
use axum::response::Response;

use super::Limits;
use super::places::{Place, Places};
use crate::token::Token;

/// Adresse du client, transmise par l'application principale à un service.
pub(crate) const CLIENT_HEADER: HeaderName = HeaderName::from_static("x-fw-client");
/// Preuve que la requête vient de l'application principale.
pub(crate) const RELAY_HEADER: HeaderName = HeaderName::from_static("x-fw-relay");
const FORWARDED_HEADER: &str = "x-forwarded-for";
/// Adresses des serveurs placés devant l'application, séparées par des virgules.
const PROXIES_VARIABLE: &str = "FW_TRUSTED_PROXIES";

/// Client à l'origine de la requête, disponible avec `Extension<Client>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Client(pub IpAddr);

/// Marque une requête déjà contrôlée par l'application principale.
#[derive(Clone, Copy)]
pub(super) struct Relayed;

/// Intermédiaires autorisés à indiquer l'adresse du client.
#[derive(Clone)]
pub(super) struct Origins {
    proxies: Arc<[IpAddr]>,
    token: Option<Token>,
}

impl Origins {
    pub(super) fn from_env() -> io::Result<Self> {
        let list = env::var(PROXIES_VARIABLE).unwrap_or_default();
        Self::new(&list, Token::optional()?)
    }

    pub(super) fn new(proxies: &str, token: Option<Token>) -> io::Result<Self> {
        let addresses = proxies
            .split(',')
            .map(str::trim)
            .filter(|text| !text.is_empty());
        let proxies: Result<_, _> = addresses.map(str::parse).collect();
        let invalid = |_| io::Error::other(format!("{PROXIES_VARIABLE} : adresses IP attendues"));
        Ok(Self {
            proxies: proxies.map_err(invalid)?,
            token,
        })
    }

    /// Adresse du client donnée par l'application principale, si la preuve est valable.
    fn relayed(&self, headers: &HeaderMap) -> Option<IpAddr> {
        let proof = headers.get(RELAY_HEADER)?.as_bytes();
        if !self.token.as_ref()?.matches(proof) {
            return None;
        }
        headers.get(CLIENT_HEADER)?.to_str().ok()?.parse().ok()
    }

    /// Un en-tête n'est cru que s'il vient d'un intermédiaire connu.
    fn client(&self, peer: IpAddr, headers: &HeaderMap) -> IpAddr {
        if !self.proxies.contains(&peer) {
            return peer;
        }
        // Le client peut écrire le début de la liste : on lit depuis la fin.
        let forwarded = headers.get_all(FORWARDED_HEADER).iter();
        let forwarded: Vec<_> = forwarded
            .flat_map(|value| value.to_str().unwrap_or_default().split(','))
            // Un intermédiaire peut écrire une adresse IPv4 sous sa forme IPv6.
            .map(|text| text.trim().parse::<IpAddr>().map(|ip| ip.to_canonical()))
            .collect();
        for address in forwarded.into_iter().rev() {
            match address {
                Ok(address) if self.proxies.contains(&address) => {}
                Ok(address) => return address,
                Err(_) => break,
            }
        }
        peer
    }
}

/// Connexions qu'une même adresse peut garder ouvertes.
///
/// Un serveur frontal connu en ouvre pour tous ses clients : il n'est pas compté.
pub(crate) struct Door {
    proxies: Arc<[IpAddr]>,
    places: Places,
}

impl Door {
    pub(crate) fn from_env(limits: &Limits) -> io::Result<Self> {
        Ok(Self::new(Origins::from_env()?, limits))
    }

    /// Porte derrière ces serveurs frontaux.
    #[cfg(test)]
    pub(crate) fn behind(proxies: &str, limits: &Limits) -> io::Result<Self> {
        Ok(Self::new(Origins::new(proxies, None)?, limits))
    }

    fn new(origins: Origins, limits: &Limits) -> Self {
        Self {
            proxies: origins.proxies,
            places: Places::new(u32::MAX, limits.connections_per_client),
        }
    }

    /// `Ok(None)` pour un serveur frontal, `Err` si l'adresse a trop de connexions.
    pub(crate) fn enter(&self, peer: IpAddr) -> Result<Option<Place>, TooManyConnections> {
        let peer = peer.to_canonical();
        if self.proxies.contains(&peer) {
            return Ok(None);
        }
        let place = self.places.take(Client(peer).network());
        place.map(Some).ok_or(TooManyConnections)
    }
}

/// Refus d'une nouvelle connexion.
#[derive(Debug)]
pub(crate) struct TooManyConnections;

pub(super) async fn identify(
    State(origins): State<Origins>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    mut request: Request,
    next: Next,
) -> Response {
    let relayed = origins.relayed(request.headers());
    let client =
        relayed.unwrap_or_else(|| origins.client(peer.ip().to_canonical(), request.headers()));
    if relayed.is_some() {
        request.extensions_mut().insert(Relayed);
    }
    request.headers_mut().remove(CLIENT_HEADER);
    request.headers_mut().remove(RELAY_HEADER);
    request.extensions_mut().insert(Client(client));
    next.run(request).await
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECRET: &str = "0123456789abcdef0123456789abcdef";

    fn client(peer: &str, headers: &[(&'static str, &str)]) -> String {
        let origins = Origins::new("10.0.0.1, 10.0.0.2", Some(Token::new(SECRET).unwrap()));
        let headers = headers
            .iter()
            .map(|(name, value)| (HeaderName::from_static(name), value.parse().unwrap()))
            .collect();
        let origins = origins.unwrap();
        let peer = peer.parse().unwrap();
        let relayed = origins.relayed(&headers);
        relayed
            .unwrap_or_else(|| origins.client(peer, &headers))
            .to_string()
    }

    #[test]
    fn ne_croit_que_les_intermediaires_connus() {
        let forged = ("x-forwarded-for", "1.1.1.1");
        assert_eq!(client("9.9.9.9", &[forged]), "9.9.9.9");
        assert_eq!(client("10.0.0.1", &[forged]), "1.1.1.1");
        assert_eq!(
            client(
                "10.0.0.1",
                &[("x-forwarded-for", "6.6.6.6, 1.1.1.1, 10.0.0.2")]
            ),
            "1.1.1.1"
        );
        assert_eq!(
            client("10.0.0.1", &[("x-forwarded-for", "1.1.1.1, faux")]),
            "10.0.0.1"
        );
        assert_eq!(
            client("10.0.0.1", &[("x-forwarded-for", "::ffff:1.1.1.1")]),
            "1.1.1.1"
        );
        let address = ("x-fw-client", "2.2.2.2");
        assert_eq!(client("9.9.9.9", &[address]), "9.9.9.9");
        assert_eq!(
            client("9.9.9.9", &[address, ("x-fw-relay", "faux")]),
            "9.9.9.9"
        );
        assert_eq!(
            client("9.9.9.9", &[address, ("x-fw-relay", SECRET)]),
            "2.2.2.2"
        );
        assert!(Origins::new("nginx", None).is_err());
    }
}
