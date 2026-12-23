//! Liens envoyés par message pour choisir un mot de passe.
//!
//! Le même lien crée un compte ou remplace un mot de passe oublié. L'adresse est donc
//! prouvée avant l'existence du compte, et le mot de passe choisi par son propriétaire.

use std::sync::Arc;
use std::time::Duration;

use fw_mail::{Mailer, Message};
use fw_runtime::{Error, ErrorKind, Result};

use crate::accounts::{normalize_email, now};
use crate::browser::Browser;
use crate::{Accounts, password, token};

/// Durée d'un lien.
const VALIDITY: Duration = Duration::from_hours(1);
/// Messages par minute vers une même adresse, quel que soit le demandeur.
const MESSAGES_PER_ADDRESS: u32 = 3;

/// Demande à l'origine d'un message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    /// La personne veut créer un compte.
    Registration,
    /// La personne ne connaît plus son mot de passe.
    ForgottenPassword,
}

impl Accounts {
    /// Indique si l'application envoie des messages.
    #[must_use]
    pub fn sends_messages(&self) -> bool {
        self.mailer.is_some()
    }

    /// Envoie un lien pour choisir un mot de passe.
    ///
    /// La réponse et sa durée sont les mêmes que le compte existe ou non : la recherche se
    /// fait ensuite.
    ///
    /// # Errors
    ///
    /// Renvoie une erreur si l'adresse est mal écrite, si les inscriptions sont fermées ou
    /// après trop de demandes.
    pub fn invite(self: &Arc<Self>, browser: &Browser, email: &str, reason: Reason) -> Result<()> {
        let mailer = self.mailer.clone().ok_or_else(|| {
            Error::new(
                ErrorKind::NotFound,
                "cette application n'envoie pas de message",
            )
        })?;
        if reason == Reason::Registration {
            self.ensure_open()?;
        }
        let email = normalize_email(email)?;
        // La tentative reste comptée : seul le nombre de demandes importe.
        self.attempt(&format!("message {email}"), browser.client)?;
        let accounts = Arc::clone(self);
        tokio::spawn(async move {
            if let Err(error) = accounts.prepare(&mailer, email, reason).await {
                tracing::error!("préparation d'un message : {error}");
            }
        });
        Ok(())
    }

    async fn prepare(&self, mailer: &Mailer, email: String, reason: Reason) -> Result<()> {
        let is_known = self.store.find_by_email(&email).await?.is_some();
        if !is_known && reason == Reason::ForgottenPassword {
            return Ok(());
        }
        let key = format!("destinataire {email}");
        if !self.throttle.attempt(&key, MESSAGES_PER_ADDRESS) {
            tracing::warn!("trop de messages demandés pour une même adresse");
            return Ok(());
        }
        let token = token::random()?;
        let now = now();
        let expires_at = now.saturating_add_unsigned(VALIDITY.as_secs());
        self.store
            .add_invitation(token::digest(&token), &email, now, expires_at)
            .await?;
        let link = mailer.link(&format!("{}?jeton={token}", self.settings.password_page));
        mailer.send_later(message(email, self.settings.issuer, &link, is_known));
        Ok(())
    }

    /// Rend l'adresse liée à un jeton, sans l'utiliser.
    ///
    /// Certains logiciels ouvrent les liens des messages avant la personne.
    ///
    /// # Errors
    ///
    /// Renvoie [`ErrorKind::NotFound`] si le lien a expiré ou déjà servi.
    pub async fn invited(&self, token: &str) -> Result<String> {
        let found = self.store.invitation(&token::digest(token), now()).await?;
        found.ok_or_else(expired)
    }

    /// Crée le compte ou remplace son mot de passe, puis ferme toutes ses sessions.
    ///
    /// La double authentification reste exigée à la connexion.
    ///
    /// # Errors
    ///
    /// Renvoie une erreur si le lien a expiré ou déjà servi, ou si le mot de passe est refusé.
    /// Dans ce dernier cas, le lien reste utilisable.
    pub async fn choose_password(&self, token: &str, password: String) -> Result<()> {
        password::validate("password", &password)?;
        self.invited(token).await?;
        let hash = self.passwords.hash(password).await?;
        let digest = token::digest(token);
        let taken = self.store.take_invitation(&digest, now()).await?;
        let email = taken.ok_or_else(expired)?;
        match self.store.find_by_email(&email).await? {
            Some(account) => self.store.replace_password(account.id, hash).await,
            None => {
                self.ensure_open()?;
                self.store.create(&email, hash, &[], now()).await?;
                Ok(())
            }
        }
    }
}

fn expired() -> Error {
    Error::new(ErrorKind::NotFound, "ce lien a expiré ou a déjà servi")
}

fn message(to: String, application: &str, link: &str, is_known: bool) -> Message {
    let (subject, request) = if is_known {
        (
            "choisir un nouveau mot de passe",
            "Un compte existe avec cette adresse. Pour choisir un nouveau mot de passe, ouvrez ce lien :",
        )
    } else {
        (
            "confirmer votre adresse",
            "Pour confirmer cette adresse et créer votre compte, ouvrez ce lien :",
        )
    };
    Message {
        to,
        subject: format!("{application} : {subject}"),
        text: format!(
            "Bonjour,\n\n{request}\n\n{link}\n\nIl fonctionne une seule fois, pendant une heure.\nSi vous n'avez rien demandé, ignorez ce message : rien ne change."
        ),
    }
}
