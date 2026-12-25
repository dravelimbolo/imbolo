//! Règles des comptes et des sessions.

use std::env;
use std::net::IpAddr;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use imbolo_data::sea_orm::DatabaseConnection;
use imbolo_mail::Mailer;
use imbolo_runtime::access::Identity;
use imbolo_runtime::{Error, ErrorKind, Result};
use tokio::sync::OnceCell;

use crate::browser::{Browser, Credentials, PasswordChange};
use crate::external::Providers;
use crate::password::{self, Passwords};
use crate::preferences::Preferences;
use crate::store::{Account, Store};
use crate::throttle::Throttle;
use crate::{ADMIN_EMAIL_VARIABLE, ADMIN_PASSWORD_VARIABLE, ADMINISTRATOR, token};

/// Échecs par minute pour un compte depuis une même adresse.
const FAILURES_PER_ACCOUNT: u32 = 5;
/// Échecs et inscriptions par minute depuis une même adresse, tous comptes confondus.
const FAILURES_PER_CLIENT: u32 = 20;
/// Codes faux par heure pour un compte, toutes adresses confondues.
///
/// Seul quelqu'un qui connaît le mot de passe peut les épuiser.
const WRONG_CODES_PER_ACCOUNT: u32 = 20;
const WRONG_CODES_WINDOW: Duration = Duration::from_hours(1);
/// Signes qui séparent un nom d'une adresse, ou deux adresses, dans un message.
const ADDRESS_SEPARATORS: [char; 10] = ['<', '>', '(', ')', '[', ']', ',', ';', ':', '"'];
/// Remplace `FAILURES_PER_CLIENT`, par exemple pour un bureau qui partage une adresse.
const CLIENT_LIMIT_VARIABLE: &str = "FW_LOGIN_LIMIT";
const MAXIMUM_EMAIL_LENGTH: usize = 254;
const MAXIMUM_ROLE_LENGTH: usize = 40;

/// Choix de l'application.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Settings {
    /// Autorise chacun à créer son compte.
    pub open_registration: bool,
    /// Nom affiché par l'application de double authentification.
    pub issuer: &'static str,
    /// Durée d'une session, sans prolongation.
    pub session: Duration,
    /// Page où choisir un mot de passe, ouverte par le lien d'un message.
    pub password_page: &'static str,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            open_registration: true,
            issuer: "Application",
            session: Duration::from_hours(7 * 24),
            password_page: "/auth/pages/mot-de-passe/choix",
        }
    }
}

/// Comptes d'une application.
pub struct Accounts {
    pub(crate) store: Store,
    pub(crate) settings: Settings,
    pub(crate) passwords: Passwords,
    pub(crate) providers: Providers,
    pub(crate) throttle: Throttle,
    failures_per_client: u32,
    pub(crate) mailer: Option<Mailer>,
    administrator: OnceCell<()>,
}

/// Session qui vient d'être ouverte.
pub(crate) struct Session {
    pub(crate) token: String,
    pub(crate) seconds: u64,
    pub(crate) identity: Identity,
    pub(crate) preferences: Preferences,
}

/// Tentative de connexion, comptée comme un échec tant qu'elle n'a pas réussi.
pub(crate) struct Attempt<'a> {
    throttle: &'a Throttle,
    keys: [String; 2],
}

/// Une valeur illisible garde la limite par défaut, la plus prudente.
fn failures_per_client() -> u32 {
    let Ok(text) = env::var(CLIENT_LIMIT_VARIABLE) else {
        return FAILURES_PER_CLIENT;
    };
    text.parse().unwrap_or_else(|_| {
        tracing::warn!(
            "{CLIENT_LIMIT_VARIABLE} n'est pas un nombre : {FAILURES_PER_CLIENT} employé"
        );
        FAILURES_PER_CLIENT
    })
}

impl Attempt<'_> {
    pub(crate) fn succeed(self) {
        for key in &self.keys {
            self.throttle.succeed(key);
        }
    }
}

impl Accounts {
    /// Prépare les comptes sur la base du module.
    #[must_use]
    pub fn new(database: DatabaseConnection, settings: Settings) -> Self {
        Self {
            store: Store(database),
            settings,
            passwords: Passwords::new(),
            providers: Providers::default(),
            throttle: Throttle::default(),
            failures_per_client: failures_per_client(),
            mailer: None,
            administrator: OnceCell::new(),
        }
    }

    /// Active les messages : une adresse est confirmée avant la création du compte, et un
    /// mot de passe oublié peut être remplacé.
    #[must_use]
    pub fn with_mailer(mut self, mailer: Mailer) -> Self {
        self.mailer = Some(mailer);
        self
    }

    /// Retrouve la personne liée à un jeton de session.
    ///
    /// # Errors
    ///
    /// Renvoie [`ErrorKind::Unauthenticated`] si la session est inconnue ou expirée.
    pub async fn authenticate(&self, token: &str) -> Result<Identity> {
        let digest = token::digest(token);
        let id = self.store.session_account(&digest, now()).await?;
        let id = id.ok_or_else(|| Error::new(ErrorKind::Unauthenticated, "session expirée"))?;
        self.identity(id).await
    }

    /// Crée un compte sans confirmer l'adresse.
    ///
    /// # Errors
    ///
    /// Renvoie une erreur si l'adresse est déjà utilisée, si une valeur est refusée, si les
    /// inscriptions sont fermées ou après trop de demandes.
    pub async fn register(
        &self,
        browser: &Browser,
        email: &str,
        password: String,
    ) -> Result<Identity> {
        self.ensure_open()?;
        self.limit("inscription", browser.client)?;
        // Personne ne doit pouvoir prendre l'adresse de l'administrateur avant lui.
        self.administrator
            .get_or_try_init(|| self.create_administrator())
            .await?;
        let account = self.create(email, password, &[]).await?;
        self.identity(account.id).await
    }

    /// Refuse une inscription si l'application les a fermées.
    pub(crate) fn ensure_open(&self) -> Result<()> {
        if self.settings.open_registration {
            return Ok(());
        }
        Err(Error::new(
            ErrorKind::Forbidden,
            "les inscriptions sont fermées",
        ))
    }

    pub(crate) async fn create(
        &self,
        email: &str,
        password: String,
        roles: &[String],
    ) -> Result<Account> {
        let email = normalize_email(email)?;
        password::validate("password", &password)?;
        let hash = self.passwords.hash(password).await?;
        self.store.create(&email, hash, roles, now()).await
    }

    /// Ouvre une session. `previous` est fermée : le jeton change à chaque connexion.
    pub(crate) async fn login(
        &self,
        credentials: Credentials,
        client: IpAddr,
        previous: Option<String>,
    ) -> Result<Session> {
        self.administrator
            .get_or_try_init(|| self.create_administrator())
            .await?;
        // Une adresse mal écrite suit le même chemin qu'un compte absent.
        let Credentials {
            email,
            password,
            code,
        } = credentials;
        let email = normalize_email(&email).unwrap_or_default();
        let account = self.verify(&email, password, code, client).await?;
        if let Some(previous) = previous {
            self.logout(&previous).await?;
        }
        self.open_session(account.id, Some(&account.password_hash))
            .await
    }

    /// Ouvre une session. `password_hash` est l'empreinte qui vient d'être vérifiée : si le mot
    /// de passe a changé entre-temps, la session est refusée.
    pub(crate) async fn open_session(
        &self,
        id: i64,
        password_hash: Option<&str>,
    ) -> Result<Session> {
        let now = now();
        self.store.forget_expired_sessions(now).await?;
        let token = token::random()?;
        let seconds = self.settings.session.as_secs();
        let expires_at = now.saturating_add_unsigned(seconds);
        let digest = token::digest(&token);
        let opened = self
            .store
            .open_session(digest, id, expires_at, password_hash);
        if !opened.await? {
            return Err(wrong_password());
        }
        let identity = self.identity(id).await?;
        Ok(Session {
            token,
            seconds,
            identity,
            preferences: self.preferences(id).await?,
        })
    }

    /// Compte la tentative, ou la refuse si la limite est atteinte.
    pub(crate) fn attempt(&self, email: &str, client: IpAddr) -> Result<Attempt<'_>> {
        let client = client.to_string();
        let pair = format!("{client} {email}");
        let is_allowed = self.throttle.attempt(&client, self.failures_per_client)
            && self.throttle.attempt(&pair, FAILURES_PER_ACCOUNT);
        if !is_allowed {
            return Err(too_many_attempts());
        }
        Ok(Attempt {
            throttle: &self.throttle,
            keys: [client, pair],
        })
    }

    /// Limite une demande publique et coûteuse, réussie ou non, depuis une même adresse.
    pub(crate) fn limit(&self, action: &str, client: IpAddr) -> Result<()> {
        let key = format!("{action} {client}");
        if self.throttle.attempt(&key, self.failures_per_client) {
            return Ok(());
        }
        Err(too_many_attempts())
    }

    /// Compte un code avant de l'examiner. Rend `false` si le compte en a trop reçu de faux.
    pub(crate) fn allows_code(&self, id: i64) -> bool {
        let key = wrong_codes(id);
        let window = WRONG_CODES_WINDOW;
        let is_allowed = self
            .throttle
            .attempt_within(&key, WRONG_CODES_PER_ACCOUNT, window);
        if !is_allowed {
            tracing::warn!(
                account = id,
                "trop de codes faux avec le bon mot de passe : il est sans doute connu d'un tiers"
            );
        }
        is_allowed
    }

    /// Un code valable ne compte pas.
    pub(crate) fn forgive_code(&self, id: i64) {
        self.throttle.succeed(&wrong_codes(id));
    }

    /// Vérifie le mot de passe, puis le code si le compte en exige un.
    pub(crate) async fn verify(
        &self,
        email: &str,
        password: String,
        code: Option<String>,
        client: IpAddr,
    ) -> Result<Account> {
        let attempt = self.attempt(email, client)?;
        let account = self.store.find_by_email(email).await?;
        let hash = account
            .as_ref()
            .map(|account| account.password_hash.clone());
        let is_correct = self.passwords.verify(password, hash).await?;
        let Some(account) = account.filter(|_| is_correct) else {
            return Err(wrong_password());
        };
        let checked = self.check_second_factor(&account, code.as_deref()).await;
        // Demander le code après le mot de passe est le parcours normal, pas un essai raté.
        if checked.is_ok() || code.is_none() {
            attempt.succeed();
        }
        checked.map(|()| account)
    }

    pub(crate) async fn logout(&self, token: &str) -> Result<()> {
        self.store.close_session(&token::digest(token)).await
    }

    /// Remplace le mot de passe et ferme toutes les sessions du compte.
    pub(crate) async fn change_password(
        &self,
        id: i64,
        change: PasswordChange,
        client: IpAddr,
    ) -> Result<()> {
        let PasswordChange { current, new, code } = change;
        let account = self.store.find(id).await?.ok_or_else(unknown_account)?;
        let account = self.verify(&account.email, current, code, client).await?;
        password::validate("new", &new)?;
        let hash = self.passwords.hash(new).await?;
        self.store.forget_invitations(&account.email).await?;
        let verified = Some(account.password_hash.as_str());
        if self.store.replace_password(id, hash, verified).await? {
            return Ok(());
        }
        Err(wrong_password())
    }

    pub(crate) async fn list(&self, page: u64, size: u64) -> Result<Vec<(String, Identity)>> {
        let mut accounts = Vec::new();
        for account in self.store.list(page, size).await? {
            accounts.push((account.email, self.identity(account.id).await?));
        }
        Ok(accounts)
    }

    /// Remplace les rôles d'un compte. `author` ne peut pas se retirer l'administration.
    pub(crate) async fn set_roles(
        &self,
        author: i64,
        id: i64,
        mut roles: Vec<String>,
    ) -> Result<Identity> {
        roles.sort();
        roles.dedup();
        if !roles.iter().all(|role| is_role(role)) {
            return Err(Error::new(
                ErrorKind::Invalid,
                "un rôle s'écrit en minuscules, par exemple redacteur",
            ));
        }
        if author == id && !roles.iter().any(|role| role == ADMINISTRATOR) {
            return Err(Error::new(
                ErrorKind::Conflict,
                "un autre administrateur doit retirer ce rôle",
            ));
        }
        self.store.find(id).await?.ok_or_else(unknown_account)?;
        self.store.replace_roles(id, &roles).await?;
        Ok(Identity { id, roles })
    }

    async fn identity(&self, id: i64) -> Result<Identity> {
        let roles = self.store.roles(id).await?;
        Ok(Identity { id, roles })
    }

    /// Crée le premier administrateur. Un compte existant n'est jamais modifié.
    async fn create_administrator(&self) -> Result<()> {
        let variables = (
            env::var(ADMIN_EMAIL_VARIABLE),
            env::var(ADMIN_PASSWORD_VARIABLE),
        );
        let (Ok(email), Ok(password)) = variables else {
            return Ok(());
        };
        let existing = self.store.find_by_email(&normalize_email(&email)?).await?;
        if let Some(account) = existing {
            let roles = self.store.roles(account.id).await?;
            if !roles.iter().any(|role| role == ADMINISTRATOR) {
                tracing::warn!(
                    "{ADMIN_EMAIL_VARIABLE} désigne un compte sans le rôle {ADMINISTRATOR} : aucun administrateur n'est créé"
                );
            }
            return Ok(());
        }
        match self
            .create(&email, password, &[ADMINISTRATOR.to_owned()])
            .await
        {
            // Un autre exemplaire de l'application vient de le créer.
            Err(error) if error.kind == ErrorKind::Conflict => Ok(()),
            created => created.map(|_| ()),
        }
    }
}

/// Refus d'un seul champ, avec la même explication en tête et à côté du champ.
pub(crate) fn invalid_field(name: &str, message: String) -> Error {
    let mut error = Error::invalid_fields([(name, message.clone())]);
    error.message = message;
    error
}

fn wrong_password() -> Error {
    Error::new(
        ErrorKind::Unauthenticated,
        "adresse ou mot de passe incorrect",
    )
}

fn too_many_attempts() -> Error {
    Error::new(
        ErrorKind::TooManyRequests,
        "trop de tentatives, réessayer dans une minute",
    )
}

fn wrong_codes(id: i64) -> String {
    format!("code {id}")
}

pub(crate) fn unknown_account() -> Error {
    Error::new(ErrorKind::NotFound, "compte introuvable")
}

pub(crate) fn now() -> i64 {
    let elapsed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    i64::try_from(elapsed.as_secs()).unwrap_or(i64::MAX)
}

/// Seule la forme est contrôlée : un message de confirmation est l'unique preuve réelle.
pub(crate) fn normalize_email(text: &str) -> Result<String> {
    let email = text.trim().to_lowercase();
    let is_valid = email.split_once('@').is_some_and(|(name, domain)| {
        !name.is_empty() && domain.contains('.') && !domain.contains('@')
    });
    let is_forbidden =
        |c: char| c.is_whitespace() || c.is_control() || ADDRESS_SEPARATORS.contains(&c);
    let is_clean = !email.chars().any(is_forbidden);
    if is_valid && is_clean && email.len() <= MAXIMUM_EMAIL_LENGTH {
        return Ok(email);
    }
    Err(invalid_field(
        "email",
        "adresse électronique invalide".to_owned(),
    ))
}

fn is_role(text: &str) -> bool {
    let allowed = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_';
    !text.is_empty() && text.len() <= MAXIMUM_ROLE_LENGTH && text.chars().all(allowed)
}

#[cfg(test)]
mod tests {
    use imbolo_data::Kind;
    use imbolo_data::migration::Migrator;
    use imbolo_data::sea_orm::{ConnectOptions, Database};

    use super::*;

    async fn accounts() -> Accounts {
        let mut options = ConnectOptions::new("sqlite::memory:");
        options.max_connections(1);
        let database = Database::connect(options).await.unwrap();
        let migrator = Migrator::new("auth", Kind::Sqlite, crate::migrations);
        migrator.apply(&database).await.unwrap();
        Accounts::new(database, Settings::default())
    }

    /// Une connexion vérifiée avec l'ancien mot de passe se termine après son changement.
    #[tokio::test]
    async fn un_ancien_mot_de_passe_n_ouvre_plus_rien() {
        let accounts = accounts().await;
        let password = "une phrase assez longue".to_owned();
        let account = accounts.create("ada@exemple.fr", password, &[]).await;
        let account = account.unwrap();
        let old = Some(account.password_hash.as_str());
        assert!(accounts.open_session(account.id, old).await.is_ok());

        let store = &accounts.store;
        let changed = store.replace_password(account.id, "nouvelle".to_owned(), old);
        assert!(changed.await.unwrap());
        let late = accounts.open_session(account.id, old).await.err().unwrap();
        assert_eq!(late.kind, ErrorKind::Unauthenticated);
        // Un second changement, parti avec l'ancien mot de passe, n'écrase pas le premier.
        let late = store.replace_password(account.id, "voleur".to_owned(), old);
        assert!(!late.await.unwrap());
        let kept = store.find(account.id).await.unwrap().unwrap();
        assert_eq!(kept.password_hash, "nouvelle");
    }

    #[tokio::test]
    async fn une_page_demesuree_est_vide() {
        let accounts = accounts().await;
        assert!(accounts.list(u64::MAX, 100).await.unwrap().is_empty());
    }
}
