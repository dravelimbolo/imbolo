//! Envoi de messages électroniques.
//!
//! En développement et dans les tests, les messages sont écrits dans un dossier.

mod settings;
mod transport;

use std::io;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use imbolo_runtime::{Error, ErrorKind, Result};
use lettre::message::{Mailbox, header::ContentType};

use settings::Settings;
use transport::Transport;

pub use settings::{FROM_VARIABLE, PUBLIC_URL_VARIABLE, URL_VARIABLE};
pub use transport::DIRECTORY;

/// Attentes avant chaque nouvel essai.
const RETRIES: [Duration; 2] = [Duration::from_secs(2), Duration::from_secs(15)];

/// Message en texte simple, lisible partout.
///
/// Il peut contenir un lien secret : ce type n'est pas affichable.
#[derive(Clone, PartialEq, Eq)]
pub struct Message {
    /// Adresse du destinataire.
    pub to: String,
    /// Objet.
    pub subject: String,
    /// Contenu.
    pub text: String,
}

/// Envoie des messages. La copie est peu coûteuse.
#[derive(Clone)]
pub struct Mailer(Arc<Inner>);

struct Inner {
    from: Mailbox,
    public_url: String,
    transport: Transport,
}

impl Mailer {
    /// Lit les réglages.
    ///
    /// # Errors
    ///
    /// Renvoie une erreur si un réglage manque ou si le serveur n'est pas chiffré.
    /// L'erreur cite la variable, jamais sa valeur.
    pub fn from_env() -> io::Result<Self> {
        Self::new(Settings::from_env()).map_err(io::Error::other)
    }

    /// Écrit les messages dans le dossier [`DIRECTORY`] de `data`, sans rien envoyer.
    ///
    /// # Errors
    ///
    /// Ne renvoie pas d'erreur : le dossier est créé au premier message.
    pub fn to_directory(data: PathBuf) -> io::Result<Self> {
        let settings = Settings {
            url: None,
            from: None,
            public_url: None,
            address: None,
            data,
            is_development: true,
        };
        Self::new(settings).map_err(io::Error::other)
    }

    fn new(settings: Settings) -> std::result::Result<Self, String> {
        let (from, public_url) = (settings.from()?, settings.public_url()?);
        let transport = Transport::new(settings)?;
        Ok(Self(Arc::new(Inner {
            from,
            public_url,
            transport,
        })))
    }

    /// Adresse complète d'une page de l'application, à placer dans un message.
    ///
    /// Elle vient de la configuration : une requête ne peut pas la changer.
    #[must_use]
    pub fn link(&self, path: &str) -> String {
        format!("{}{path}", self.0.public_url)
    }

    /// Envoie un message et attend la réponse du serveur.
    ///
    /// # Errors
    ///
    /// Renvoie [`ErrorKind::Invalid`] si l'adresse est refusée et
    /// [`ErrorKind::Unavailable`] si le serveur ne répond pas.
    pub async fn send(&self, message: &Message) -> Result<()> {
        let to: Mailbox = message
            .to
            .parse()
            .map_err(|_| Error::new(ErrorKind::Invalid, "adresse électronique invalide"))?;
        let email = lettre::Message::builder()
            .from(self.0.from.clone())
            .to(to)
            .subject(&message.subject)
            .header(ContentType::TEXT_PLAIN)
            .body(message.text.clone())
            .map_err(|error| unavailable(&error.to_string()))?;
        let sent = self.0.transport.send(email, message).await;
        sent.map_err(|cause| unavailable(&cause))
    }

    /// Envoie un message sans faire attendre la personne, avec deux nouveaux essais.
    ///
    /// Un message en attente est perdu si l'application s'arrête.
    pub fn send_later(&self, message: Message) {
        let mailer = self.clone();
        tokio::spawn(async move {
            for wait in RETRIES {
                match mailer.send(&message).await {
                    Err(error) if error.kind == ErrorKind::Unavailable => {
                        tokio::time::sleep(wait).await;
                    }
                    _ => return,
                }
            }
            if mailer.send(&message).await.is_err() {
                tracing::error!("message abandonné après plusieurs essais");
            }
        });
    }
}

/// Le détail va dans le journal : il peut décrire le serveur.
fn unavailable(cause: &str) -> Error {
    tracing::warn!("envoi d'un message : {cause}");
    Error::new(
        ErrorKind::Unavailable,
        "l'envoi de messages est indisponible",
    )
}

#[cfg(test)]
mod tests;
