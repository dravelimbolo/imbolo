//! Connexion par un fournisseur externe : OpenID Connect, ou OAuth 2.0 pour GitHub.

mod client;
mod config;

use std::sync::OnceLock;

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use imbolo_runtime::{Error, ErrorKind, Result};
use sha2::{Digest, Sha256};

use crate::accounts::{Accounts, Session, normalize_email, now};
use crate::store::Flow;
use crate::token;
use client::{Challenge, Profile};
use config::Provider;

/// Temps laissé à la personne chez le fournisseur.
pub(crate) const FLOW_SECONDS: u64 = 600;

/// Fournisseurs, lus à la première utilisation.
#[derive(Default)]
pub(crate) struct Providers(OnceLock<Result<Vec<Provider>>>);

impl Providers {
    fn all(&self) -> Result<&[Provider]> {
        let read = || config::from_env().map_err(|cause| client::failure(&cause));
        match self.0.get_or_init(read) {
            Ok(providers) => Ok(providers),
            Err(error) => Err(error.clone()),
        }
    }

    fn find(&self, name: &str) -> Result<&Provider> {
        let provider = self.all()?.iter().find(|provider| provider.name == name);
        provider.ok_or_else(|| Error::new(ErrorKind::NotFound, "fournisseur inconnu"))
    }
}

/// Départ vers un fournisseur.
pub(crate) struct Departure {
    pub(crate) url: String,
    /// À garder dans un cookie, pour reconnaître le navigateur au retour.
    pub(crate) state: String,
}

impl Accounts {
    /// Noms des fournisseurs externes réglés.
    ///
    /// # Errors
    ///
    /// Renvoie une erreur si un réglage est incorrect.
    pub fn provider_names(&self) -> Result<Vec<String>> {
        let providers = self.providers.all()?.iter();
        Ok(providers.map(|provider| provider.name.clone()).collect())
    }

    /// Commence une connexion. `account_id` désigne le compte à relier, s'il y en a un.
    ///
    /// Relier un compte exige une demande explicite de son propriétaire : une
    /// simple visite de lien ne doit jamais le faire.
    pub(crate) async fn depart(
        &self,
        provider: &str,
        account_id: Option<i64>,
    ) -> Result<Departure> {
        let provider = self.providers.find(provider)?;
        let (state, nonce, verifier) = (token::random()?, token::random()?, token::random()?);
        let code_challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(&verifier));
        let challenge = Challenge {
            state: &state,
            nonce: &nonce,
            code_challenge: &code_challenge,
        };
        let url = client::authorization_url(&client::http_client()?, provider, &challenge).await?;
        let now = now();
        let flow = Flow {
            digest: token::digest(&state),
            provider: provider.name.clone(),
            nonce,
            verifier,
            account_id,
            expires_at: now.saturating_add_unsigned(FLOW_SECONDS),
        };
        self.store.begin_flow(flow, now).await?;
        Ok(Departure { url, state })
    }

    /// Termine une connexion au retour du fournisseur.
    pub(crate) async fn arrive(
        &self,
        provider: &str,
        code: &str,
        state: &str,
        cookie: Option<String>,
    ) -> Result<Session> {
        let refused = || {
            Error::new(
                ErrorKind::Forbidden,
                "connexion expirée ou commencée dans un autre navigateur",
            )
        };
        if cookie.as_deref() != Some(state) {
            return Err(refused());
        }
        let flow = self.store.take_flow(&token::digest(state), now()).await?;
        let flow = flow
            .filter(|flow| flow.provider == provider)
            .ok_or_else(refused)?;
        let provider = self.providers.find(provider)?;
        let http = client::http_client()?;
        let profile = client::profile(&http, provider, code, &flow.verifier, &flow.nonce).await?;
        let known = self
            .store
            .external_account(&provider.name, &profile.subject)
            .await?;
        let id = match (flow.account_id, known) {
            (Some(current), Some(owner)) if current != owner => {
                return Err(Error::new(
                    ErrorKind::Conflict,
                    "cette identité appartient à un autre compte",
                ));
            }
            (_, Some(owner)) => owner,
            (Some(current), None) => {
                self.store
                    .link(&provider.name, &profile.subject, current)
                    .await?;
                current
            }
            (None, None) => self.create_from(&provider.name, profile).await?,
        };
        self.open_session(id, None).await
    }

    /// Crée un compte. Un compte existant n'est jamais relié sur la seule foi de son adresse.
    ///
    /// Quelqu'un a pu s'inscrire avec l'adresse d'un autre : les relier lui
    /// donnerait accès au compte de cette personne.
    async fn create_from(&self, provider: &str, profile: Profile) -> Result<i64> {
        if !self.settings.open_registration {
            return Err(Error::new(
                ErrorKind::Forbidden,
                "les inscriptions sont fermées",
            ));
        }
        let email = profile.verified_email.ok_or_else(|| {
            Error::new(
                ErrorKind::Forbidden,
                "le fournisseur n'a pas vérifié votre adresse électronique",
            )
        })?;
        let email = normalize_email(&email)?;
        if self.store.find_by_email(&email).await?.is_some() {
            return Err(Error::new(
                ErrorKind::Conflict,
                "un compte utilise déjà cette adresse : s'y connecter, puis relier ce fournisseur",
            ));
        }
        // Mot de passe inconnu de tous : la connexion classique reste impossible.
        let hash = self.passwords.hash(token::random()?).await?;
        let account = self
            .store
            .create_external(provider, &profile.subject, &email, hash, now());
        Ok(account.await?.id)
    }
}

#[cfg(test)]
mod tests;
