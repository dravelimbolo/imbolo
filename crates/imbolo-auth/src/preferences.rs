//! Langue et fuseau choisis par une personne, valables sur tous ses appareils.
//!
//! Le compte les garde. Des cookies les portent pendant la session : aucune page ne relit
//! la base pour les connaître.

use axum::http::HeaderValue;
use imbolo_runtime::access::cookie;
use imbolo_runtime::time::{self, Zone};
use imbolo_runtime::{Result, language};

use crate::Accounts;
use crate::accounts::{invalid_field, unknown_account};
use crate::browser::{Browser, Cookies};
use crate::store::Account;

/// Choix d'affichage. `None` suit le navigateur pour la langue, et le projet pour le fuseau.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Preferences {
    /// Code d'une langue déclarée par le projet, comme `fr`.
    pub language: Option<String>,
    /// Nom d'un fuseau, comme `Europe/Paris`.
    pub zone: Option<String>,
}

impl From<Account> for Preferences {
    fn from(account: Account) -> Self {
        Self {
            language: account.language,
            zone: account.zone,
        }
    }
}

impl Preferences {
    /// Cookies du choix. Une préférence absente efface celle de la personne précédente.
    pub(crate) fn cookies(&self, seconds: u64) -> [Option<HeaderValue>; 2] {
        [
            cookie::preference(language::COOKIE, self.language.as_deref(), seconds),
            cookie::preference(time::COOKIE, self.zone.as_deref(), seconds),
        ]
    }

    /// Ne garde que des valeurs connues, écrites comme le projet les écrit.
    fn checked(self, browser: &Browser) -> Result<Self> {
        let language = self.language.filter(|code| !code.is_empty()).map(|code| {
            let languages = browser.languages.as_ref();
            let found = languages.and_then(|languages| languages.find(&code));
            found
                .map(|language| language.code().to_owned())
                .ok_or_else(|| invalid_field("language", "choisir une langue proposée".to_owned()))
        });
        let zone = self.zone.filter(|name| !name.is_empty()).map(|name| {
            Zone::named(&name)
                .map(|zone| zone.name().to_owned())
                .map_err(|_| invalid_field("zone", "choisir un fuseau proposé".to_owned()))
        });
        Ok(Self {
            language: language.transpose()?,
            zone: zone.transpose()?,
        })
    }
}

impl Accounts {
    /// Lit la langue et le fuseau de la personne.
    ///
    /// # Errors
    ///
    /// Renvoie une erreur si le compte n'existe plus.
    pub async fn preferences(&self, id: i64) -> Result<Preferences> {
        let account = self.store.find(id).await?.ok_or_else(unknown_account)?;
        Ok(account.into())
    }

    /// Enregistre la langue et le fuseau de la personne. Un texte vide retire le choix.
    ///
    /// # Errors
    ///
    /// Renvoie une erreur si la langue n'est pas déclarée ou si le fuseau est inconnu.
    pub async fn set_preferences(
        &self,
        browser: &Browser,
        id: i64,
        preferences: Preferences,
    ) -> Result<(Cookies, Preferences)> {
        let preferences = preferences.checked(browser)?;
        let Preferences { language, zone } = preferences.clone();
        self.store.set_preferences(id, language, zone).await?;
        let cookies = Cookies::new(preferences.cookies(self.settings.session.as_secs()))?;
        Ok((cookies, preferences))
    }
}
