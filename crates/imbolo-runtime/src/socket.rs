//! Connexions WebSocket.
//!
//! La règle d'accès est vérifiée avant l'ouverture, puis tant que la connexion dure : une
//! déconnexion ou un rôle retiré la ferme.

use std::net::Ipv4Addr;
use std::time::Duration;

use axum::extract::FromRequestParts;
use axum::extract::ws::{CloseFrame, Message, WebSocket, WebSocketUpgrade, close_code};
use axum::http::HeaderMap;
use axum::http::request::Parts;
use axum::response::Response;
use serde::Serialize;
use serde::de::{DeserializeOwned, IgnoredAny};
use tokio::sync::{broadcast, watch};
use tokio::time::Instant;

use crate::access::{Access, Guard, admit};
use crate::protection::{Client, Connections, Permit};
use crate::{Error, ErrorKind, Result};

/// Taille maximale d'un message reçu.
const MESSAGE_LIMIT: usize = 64 * 1024;
/// Trames acceptées entre deux vérifications.
const FRAMES_PER_INTERVAL: u32 = 600;
/// Temps laissé à un client pour lire un message.
const SEND_TIMEOUT: Duration = Duration::from_secs(10);
/// Temps laissé pour annoncer la fin d'une session avant de couper.
const FAREWELL: Duration = Duration::from_secs(1);
/// Messages en attente avant de fermer un client trop lent.
const BACKLOG: usize = 256;

/// Demande d'ouverture acceptée, reçue par une route ajoutée avec
/// [`Routes::socket`](crate::access::Routes::socket).
pub struct Upgrade {
    request: WebSocketUpgrade,
    permit: Permit,
    session: Session,
    interval: Duration,
}

/// Raison donnée au client quand la règle n'est plus respectée.
#[derive(Clone, Copy)]
enum Ending {
    /// Se reconnecter ne servirait à rien.
    Revoked,
    /// Les droits n'ont pas pu être vérifiés : le client peut revenir.
    Unverified,
}

impl From<ErrorKind> for Ending {
    fn from(kind: ErrorKind) -> Self {
        match kind {
            ErrorKind::Unauthenticated | ErrorKind::Forbidden => Self::Revoked,
            _ => Self::Unverified,
        }
    }
}

/// De quoi vérifier de nouveau la règle.
struct Session {
    guard: Guard,
    access: Access,
    headers: HeaderMap,
}

impl Session {
    /// Se termine quand la règle n'est plus respectée, quoi que fasse le client ou la route.
    async fn ended(self, interval: Duration, ending: watch::Sender<Option<Ending>>) {
        let error = loop {
            tokio::time::sleep(interval).await;
            let admitted = admit(&self.guard, self.access, &self.headers).await;
            if let Err(error) = admitted {
                break error;
            }
        };
        ending.send_replace(Some(Ending::from(error.kind)));
        tokio::time::sleep(FAREWELL).await;
    }
}

impl<S: Send + Sync> FromRequestParts<S> for Upgrade {
    type Rejection = Error;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self> {
        let request = <WebSocketUpgrade as FromRequestParts<S>>::from_request_parts(parts, state);
        let request = request
            .await
            .map_err(|_| Error::new(ErrorKind::Invalid, "connexion WebSocket attendue"))?;
        // Présents seulement si la route a une règle et si le serveur applique ses limites.
        let access = parts.extensions.get::<Access>().copied();
        let connections = parts.extensions.get::<Connections>();
        let (Some(access), Some(connections)) = (access, connections) else {
            tracing::error!("route WebSocket sans règle ou sans limite");
            return Err(Error::new(ErrorKind::Internal, "erreur interne"));
        };
        let client = parts.extensions.get::<Client>();
        let client = client.map_or(Ipv4Addr::UNSPECIFIED.into(), |client| client.network());
        Ok(Self {
            request,
            permit: connections.open(client)?,
            interval: connections.interval(),
            session: Session {
                guard: parts.extensions.get().cloned().unwrap_or_default(),
                access,
                headers: parts.headers.clone(),
            },
        })
    }
}

impl Upgrade {
    /// Ouvre la connexion et la confie à `serve`. Elle se ferme quand `serve` se termine.
    pub fn run<F, A>(self, serve: F) -> Response
    where
        F: FnOnce(Socket) -> A + Send + 'static,
        A: Future<Output = ()> + Send + 'static,
    {
        let Self {
            request,
            permit,
            session,
            interval,
        } = self;
        let request = request
            .max_message_size(MESSAGE_LIMIT)
            .max_frame_size(MESSAGE_LIMIT);
        request.on_upgrade(move |stream| async move {
            let _permit = permit;
            let (sender, ending) = watch::channel(None);
            let socket = Socket {
                stream,
                ending,
                interval,
                next_check: Instant::now() + interval,
                presence: Presence::Confirmed,
                received: 0,
            };
            tokio::select! {
                () = serve(socket) => {}
                () = session.ended(interval, sender) => {}
            }
        })
    }
}

/// Dernière nouvelle du client.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Presence {
    Confirmed,
    /// Une question doit partir.
    ToAsk,
    Asked,
}

/// Connexion ouverte. Les messages sont en JSON.
pub struct Socket {
    stream: WebSocket,
    ending: watch::Receiver<Option<Ending>>,
    interval: Duration,
    next_check: Instant,
    presence: Presence,
    received: u32,
}

impl Socket {
    /// Attend un message. Rend `None` une fois la connexion fermée.
    ///
    /// Appeler cette fonction en continu, même sans attendre de message : elle s'assure aussi
    /// que le client est encore là. Elle peut être interrompue par `select!`.
    ///
    /// # Errors
    ///
    /// Un message mal formé donne une erreur sans fermer la connexion.
    pub async fn receive<T: DeserializeOwned>(&mut self) -> Option<Result<T>> {
        loop {
            self.check_presence().await?;
            let message = tokio::select! {
                biased;
                _ = self.ending.wait_for(Option::is_some) => None,
                message = tokio::time::timeout_at(self.next_check, self.stream.recv()) => {
                    Some(message)
                }
            };
            let Some(message) = message else {
                self.say_goodbye().await;
                return None;
            };
            let Ok(message) = message else { continue };
            let message = message?.ok()?;
            self.presence = Presence::Confirmed;
            self.received += 1;
            if self.received > FRAMES_PER_INTERVAL {
                self.close(close_code::POLICY, "trop de messages").await;
                return None;
            }
            match message {
                Message::Text(text) => {
                    let content = serde_json::from_str(&text);
                    let invalid = |_| Error::new(ErrorKind::Invalid, "message incorrect");
                    return Some(content.map_err(invalid));
                }
                Message::Ping(_) | Message::Pong(_) => {}
                Message::Binary(_) => {
                    self.close(close_code::UNSUPPORTED, "texte attendu").await;
                    return None;
                }
                Message::Close(_) => return None,
            }
        }
    }

    /// Rend `None` si le client ne répond plus.
    async fn check_presence(&mut self) -> Option<()> {
        if Instant::now() >= self.next_check {
            if self.presence != Presence::Confirmed {
                return None;
            }
            // Enregistré avant l'envoi : une interruption ne fait que répéter la question.
            self.presence = Presence::ToAsk;
            self.received = 0;
            self.next_check = Instant::now() + self.interval;
        }
        if self.presence == Presence::ToAsk {
            self.write(Message::Ping(Vec::new().into())).await.ok()?;
            self.presence = Presence::Asked;
        }
        Some(())
    }

    /// Envoie un message.
    ///
    /// # Errors
    ///
    /// Renvoie une erreur si le client est parti, ne lit plus ses messages ou n'a plus le droit
    /// de les recevoir.
    pub async fn send(&mut self, message: &impl Serialize) -> Result<()> {
        if self.say_goodbye().await {
            return Err(Error::new(ErrorKind::Unauthenticated, "session terminée"));
        }
        let text = serde_json::to_string(message).map_err(|error| {
            tracing::error!("message WebSocket : {error}");
            Error::new(ErrorKind::Internal, "erreur interne")
        })?;
        self.write(Message::Text(text.into())).await
    }

    /// Annonce la fin décidée par la vérification des droits. Rend `false` si elle n'a pas eu lieu.
    async fn say_goodbye(&mut self) -> bool {
        let ending = *self.ending.borrow();
        match ending {
            None => return false,
            Some(Ending::Revoked) => self.close(close_code::POLICY, "session terminée").await,
            Some(Ending::Unverified) => {
                self.close(close_code::AGAIN, "droits non vérifiés").await;
            }
        }
        true
    }

    async fn write(&mut self, message: Message) -> Result<()> {
        let sent = tokio::time::timeout(SEND_TIMEOUT, self.stream.send(message)).await;
        match sent {
            Ok(Ok(())) => Ok(()),
            _ => Err(Error::new(ErrorKind::Unavailable, "connexion interrompue")),
        }
    }

    async fn close(&mut self, code: u16, reason: &'static str) {
        let reason = reason.into();
        let frame = Message::Close(Some(CloseFrame { code, reason }));
        let _ = self.write(frame).await;
    }
}

/// Diffuse des messages aux personnes connectées à ce processus.
pub struct Hub<T>(broadcast::Sender<(Option<i64>, T)>);

impl<T> Clone for Hub<T> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

impl<T: Clone + Serialize + Send + Sync + 'static> Default for Hub<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T: Clone + Serialize + Send + Sync + 'static> Hub<T> {
    /// Commence sans personne.
    #[must_use]
    pub fn new() -> Self {
        Self(broadcast::channel(BACKLOG).0)
    }

    /// Envoie un message à un compte, ou à tous. Une personne absente ne le recevra pas.
    pub fn publish(&self, account: Option<i64>, message: T) {
        // L'erreur signifie seulement que personne n'est connecté.
        let _ = self.0.send((account, message));
    }

    /// Transmet à une connexion les messages destinés à `account`, jusqu'à sa fermeture.
    pub async fn follow(self, account: i64, mut socket: Socket) {
        let mut feed = self.0.subscribe();
        // Le canal ne doit pas rester ouvert à cause de ses propres lecteurs.
        drop(self);
        loop {
            tokio::select! {
                received = socket.receive::<IgnoredAny>() => {
                    if received.is_none() {
                        return;
                    }
                }
                message = feed.recv() => {
                    // Un client trop lent est fermé : il se reconnectera à jour.
                    let Ok((recipient, message)) = message else { return };
                    let is_concerned = recipient.is_none_or(|recipient| recipient == account);
                    if is_concerned && socket.send(&message).await.is_err() {
                        return;
                    }
                }
            }
        }
    }
}

#[cfg(test)]
pub(crate) mod tests;
