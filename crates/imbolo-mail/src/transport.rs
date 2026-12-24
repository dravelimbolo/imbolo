//! Serveur SMTP, ou dossier en développement.

use std::path::{Path, PathBuf};
use std::time::Duration;

use lettre::{AsyncSmtpTransport, AsyncTransport, Tokio1Executor};
use uuid::Uuid;

use crate::settings::Settings;
use crate::{Message, URL_VARIABLE};

/// Dossier des messages en développement, dans celui des données.
pub const DIRECTORY: &str = "messages";
const TIMEOUT: Duration = Duration::from_secs(10);

pub(crate) enum Transport {
    Smtp(AsyncSmtpTransport<Tokio1Executor>),
    Directory(PathBuf),
}

impl Transport {
    pub(crate) fn new(settings: Settings) -> Result<Self, String> {
        let Some(url) = settings.url else {
            if settings.is_development {
                return Ok(Self::Directory(settings.data.join(DIRECTORY)));
            }
            return Err(format!("{URL_VARIABLE} : serveur d'envoi à définir"));
        };
        // Le mot de passe et les liens ne doivent pas circuler en clair.
        if !settings.is_development && !is_encrypted(&url) {
            return Err(format!(
                "{URL_VARIABLE} : écrire smtps://… ou smtp://…?tls=required"
            ));
        }
        let builder = AsyncSmtpTransport::<Tokio1Executor>::from_url(&url)
            .map_err(|_| format!("{URL_VARIABLE} : adresse invalide"))?;
        Ok(Self::Smtp(builder.timeout(Some(TIMEOUT)).build()))
    }

    pub(crate) async fn send(
        &self,
        email: lettre::Message,
        message: &Message,
    ) -> Result<(), String> {
        match self {
            Self::Smtp(server) => {
                let sent = server.send(email).await;
                sent.map(|_| ()).map_err(|error| error.to_string())
            }
            Self::Directory(directory) => {
                write(directory, message).map_err(|error| error.to_string())
            }
        }
    }
}

fn is_encrypted(url: &str) -> bool {
    let options = url.split_once('?').map_or("", |(_, options)| options);
    url.starts_with("smtps://")
        || (url.starts_with("smtp://") && options.split('&').any(|option| option == "tls=required"))
}

/// Un fichier par message, complet dès qu'il porte son nom définitif.
fn write(directory: &Path, message: &Message) -> std::io::Result<()> {
    std::fs::create_dir_all(directory)?;
    let name = Uuid::new_v4().to_string();
    let draft = directory.join(format!("{name}.partiel"));
    let Message { to, subject, text } = message;
    std::fs::write(&draft, format!("À : {to}\nObjet : {subject}\n\n{text}\n"))?;
    let path = directory.join(format!("{name}.txt"));
    std::fs::rename(draft, &path)?;
    tracing::info!("message écrit dans {}", path.display());
    Ok(())
}
