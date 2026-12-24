//! Réglages lus dans l'environnement.

use std::env;
use std::path::PathBuf;

use lettre::message::Mailbox;

/// Serveur, par exemple `smtps://nom:secret@smtp.exemple.fr`.
pub const URL_VARIABLE: &str = "FW_MAIL_URL";
/// Expéditeur, par exemple `Boutique <bonjour@exemple.fr>`.
pub const FROM_VARIABLE: &str = "FW_MAIL_FROM";
/// Adresse de l'application vue par les navigateurs.
pub const PUBLIC_URL_VARIABLE: &str = "FW_PUBLIC_URL";

const DEVELOPMENT_SENDER: &str = "developpement@localhost.test";
const DEVELOPMENT_ADDRESS: &str = "127.0.0.1:3000";

/// Un secret peut s'y trouver : ce type n'est pas affichable.
pub(crate) struct Settings {
    pub(crate) url: Option<String>,
    pub(crate) from: Option<String>,
    pub(crate) public_url: Option<String>,
    pub(crate) address: Option<String>,
    pub(crate) data: PathBuf,
    pub(crate) is_development: bool,
}

impl Settings {
    pub(crate) fn from_env() -> Self {
        let read = |name| env::var(name).ok().filter(|value| !value.trim().is_empty());
        Self {
            url: read(URL_VARIABLE),
            from: read(FROM_VARIABLE),
            public_url: read(PUBLIC_URL_VARIABLE),
            address: read(imbolo_runtime::server::ADDRESS_VARIABLE),
            data: env::var_os("FW_DATA_DIR").map_or_else(|| PathBuf::from("."), PathBuf::from),
            is_development: imbolo_runtime::protection::is_development(),
        }
    }

    pub(crate) fn from(&self) -> Result<Mailbox, String> {
        let from = match &self.from {
            Some(from) => from,
            // Sans serveur, l'expéditeur n'est lu par personne.
            None if self.is_development && self.url.is_none() => DEVELOPMENT_SENDER,
            None => return Err(format!("{FROM_VARIABLE} : expéditeur à définir")),
        };
        from.parse()
            .map_err(|_| format!("{FROM_VARIABLE} : écrire Nom <adresse@exemple.fr>"))
    }

    pub(crate) fn public_url(&self) -> Result<String, String> {
        match &self.public_url {
            Some(url) if url.starts_with("https://") || self.is_development => {
                Ok(url.trim_end_matches('/').to_owned())
            }
            Some(_) => Err(format!("{PUBLIC_URL_VARIABLE} : adresse https:// attendue")),
            None if self.is_development => {
                let address = self.address.as_deref().unwrap_or(DEVELOPMENT_ADDRESS);
                Ok(format!("http://{address}"))
            }
            None => Err(format!(
                "{PUBLIC_URL_VARIABLE} : adresse de l'application à définir"
            )),
        }
    }
}
