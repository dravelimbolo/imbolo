//! Actions d'une personne sur son compte, communes à l'API et aux pages.
//!
//! Le jeton de session n'est visible que d'ici : une page reçoit un cookie déjà protégé.

use std::convert::Infallible;
use std::iter;
use std::net::{IpAddr, Ipv4Addr};

use axum::extract::FromRequestParts;
use axum::http::request::Parts;
use axum::http::{HeaderValue, header};
use axum::response::{IntoResponse, IntoResponseParts, Response, ResponseParts};
use imbolo_runtime::access::{Identity, cookie};
use imbolo_runtime::language::{Language, Languages};
use imbolo_runtime::protection::Client;
use imbolo_runtime::{Error, ErrorKind, Result};

use crate::accounts::{Accounts, Session, unknown_account};
use crate::external::{Departure, FLOW_SECONDS};
use crate::preferences::Preferences;
use crate::second_factor::Enrolment;

/// Valeurs saisies pour se connecter. Ce type n'est pas affichable.
pub struct Credentials {
    /// Adresse électronique.
    pub email: String,
    /// Mot de passe.
    pub password: String,
    /// Code du téléphone ou de secours, si la double authentification est active.
    pub code: Option<String>,
}

/// Remplacement d'un mot de passe. Ce type n'est pas affichable.
pub struct PasswordChange {
    /// Mot de passe actuel.
    pub current: String,
    /// Nouveau mot de passe.
    pub new: String,
    /// Code du téléphone ou de secours, si la double authentification est active.
    pub code: Option<String>,
}

/// Compte vu par son propriétaire.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Profile {
    /// Adresse électronique.
    pub email: String,
    /// Vrai si un code est demandé à la connexion.
    pub has_second_factor: bool,
}

/// Navigateur qui envoie la requête : son adresse et ses cookies.
pub struct Browser {
    pub(crate) client: IpAddr,
    session: Option<String>,
    flow: Option<String>,
    pub(crate) language: Option<Language>,
    pub(crate) languages: Option<Languages>,
}

impl Browser {
    /// Langues que la personne peut choisir. Aucune si le projet n'en déclare pas.
    #[must_use]
    pub fn languages(&self) -> Vec<Language> {
        let languages = self.languages.iter().flat_map(Languages::iter);
        languages.cloned().collect()
    }
}

impl<S: Sync> FromRequestParts<S> for Browser {
    type Rejection = Infallible;

    async fn from_request_parts(
        parts: &mut Parts,
        _: &S,
    ) -> std::result::Result<Self, Self::Rejection> {
        let client = parts.extensions.get::<Client>();
        Ok(Self {
            // Sans adresse, toutes les tentatives partagent la même limite.
            client: client.map_or(Ipv4Addr::UNSPECIFIED.into(), |client| client.network()),
            session: cookie::SESSION.read(&parts.headers),
            flow: cookie::SIGN_IN.read(&parts.headers),
            language: parts.extensions.get().cloned(),
            languages: parts.extensions.get().cloned(),
        })
    }
}

/// Cookies à joindre à la réponse, qui ne doit alors rester dans aucun cache.
#[must_use]
pub struct Cookies(Vec<HeaderValue>);

impl Cookies {
    pub(crate) fn new(values: impl IntoIterator<Item = Option<HeaderValue>>) -> Result<Self> {
        let values: Option<Vec<_>> = values.into_iter().collect();
        let values = values.ok_or_else(|| Error::new(ErrorKind::Internal, "erreur interne"))?;
        Ok(Self(values))
    }

    /// Session ouverte, avec la langue et le fuseau du compte.
    fn session(session: &Session) -> impl Iterator<Item = Option<HeaderValue>> {
        let opened = cookie::SESSION.open(&session.token, session.seconds);
        iter::once(opened).chain(session.preferences.cookies(session.seconds))
    }
}

impl IntoResponseParts for Cookies {
    type Error = Infallible;

    fn into_response_parts(
        self,
        mut parts: ResponseParts,
    ) -> std::result::Result<ResponseParts, Self::Error> {
        let headers = parts.headers_mut();
        headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
        for value in self.0 {
            headers.append(header::SET_COOKIE, value);
        }
        Ok(parts)
    }
}

impl IntoResponse for Cookies {
    fn into_response(self) -> Response {
        (self, ()).into_response()
    }
}

impl Accounts {
    /// Ouvre une session et ferme la précédente.
    ///
    /// # Errors
    ///
    /// Renvoie [`ErrorKind::Unauthenticated`] si une valeur est fausse. Le champ `code`
    /// porte une erreur si un code est nécessaire.
    pub async fn sign_in(
        &self,
        browser: Browser,
        credentials: Credentials,
    ) -> Result<(Cookies, Identity)> {
        let session = self
            .login(credentials, browser.client, browser.session)
            .await?;
        let cookies = Cookies::new(Cookies::session(&session))?;
        Ok((cookies, session.identity))
    }

    /// Ferme la session, si elle existe.
    ///
    /// # Errors
    ///
    /// Renvoie une erreur si la base est injoignable.
    pub async fn sign_out(&self, browser: Browser) -> Result<Cookies> {
        if let Some(token) = browser.session {
            self.logout(&token).await?;
        }
        let forgotten = Preferences::default().cookies(0);
        Cookies::new(iter::once(cookie::SESSION.close()).chain(forgotten))
    }

    /// Remplace le mot de passe et ferme toutes les sessions du compte.
    ///
    /// # Errors
    ///
    /// Renvoie une erreur si une valeur est fausse ou si le nouveau mot de passe est refusé.
    pub async fn replace_password(
        &self,
        browser: Browser,
        id: i64,
        change: PasswordChange,
    ) -> Result<Cookies> {
        self.change_password(id, change, browser.client).await?;
        Cookies::new([cookie::SESSION.close()])
    }

    /// Lit le compte de la personne.
    ///
    /// # Errors
    ///
    /// Renvoie [`ErrorKind::NotFound`] si le compte n'existe plus.
    pub async fn profile(&self, id: i64) -> Result<Profile> {
        let account = self.store.find(id).await?.ok_or_else(unknown_account)?;
        let factor = self.store.second_factor(id).await?;
        Ok(Profile {
            email: account.email,
            has_second_factor: factor.is_some_and(|factor| factor.active),
        })
    }

    /// Prépare la double authentification, sans effet avant son activation.
    ///
    /// # Errors
    ///
    /// Renvoie une erreur si le mot de passe est faux ou si elle est déjà active.
    pub async fn prepare_second_factor(
        &self,
        browser: &Browser,
        id: i64,
        password: String,
    ) -> Result<Enrolment> {
        self.enrol(id, password, browser.client).await
    }

    /// Active la double authentification et rend les codes de secours, une seule fois.
    ///
    /// # Errors
    ///
    /// Renvoie une erreur si le code est faux ou si rien n'est préparé.
    pub async fn activate_second_factor(
        &self,
        browser: &Browser,
        id: i64,
        code: &str,
    ) -> Result<Vec<String>> {
        self.activate(id, code, browser.client).await
    }

    /// Retire la double authentification.
    ///
    /// # Errors
    ///
    /// Renvoie une erreur si le mot de passe ou le code est faux.
    pub async fn remove_second_factor(
        &self,
        browser: &Browser,
        id: i64,
        password: String,
        code: String,
    ) -> Result<()> {
        self.deactivate(id, password, code, browser.client).await
    }

    /// Commence une connexion externe et rend la page du fournisseur.
    ///
    /// `account` désigne le compte à relier. Ne le donner qu'après une demande explicite
    /// de son propriétaire, jamais à l'ouverture d'un lien.
    ///
    /// # Errors
    ///
    /// Renvoie [`ErrorKind::NotFound`] si le fournisseur est inconnu.
    pub async fn leave(&self, provider: &str, account: Option<i64>) -> Result<(Cookies, String)> {
        let Departure { url, state } = self.depart(provider, account).await?;
        let cookies = Cookies::new([cookie::SIGN_IN.open(&state, FLOW_SECONDS)])?;
        Ok((cookies, url))
    }

    /// Termine une connexion externe au retour du fournisseur.
    pub(crate) async fn come_back(
        &self,
        browser: Browser,
        provider: &str,
        code: &str,
        state: &str,
    ) -> Result<Cookies> {
        let session = self.arrive(provider, code, state, browser.flow).await?;
        if let Some(previous) = browser.session {
            self.logout(&previous).await?;
        }
        Cookies::new(Cookies::session(&session).chain([cookie::SIGN_IN.close()]))
    }
}
