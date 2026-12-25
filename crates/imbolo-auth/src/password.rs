//! Mots de passe, hachés avec Argon2id.

use std::sync::Arc;
use std::thread::available_parallelism;
use std::time::Duration;

use argon2::Argon2;
use argon2::password_hash::phc::PasswordHash;
use argon2::password_hash::{PasswordHasher, PasswordVerifier};
use imbolo_runtime::{Error, ErrorKind, Result};

use crate::accounts::invalid_field;
use tokio::sync::{OnceCell, Semaphore};

const MINIMUM_CHARACTERS: usize = 12;
const MAXIMUM_BYTES: usize = 256;
/// Attente avant de refuser un calcul : un afflux ne fait pas patienter tout le monde.
const MAXIMUM_WAIT: Duration = Duration::from_secs(10);

/// Hache et vérifie, sans bloquer les autres requêtes.
pub(crate) struct Passwords {
    /// Chaque calcul occupe 19 Mio et un cœur : leur nombre simultané est borné.
    slots: Arc<Semaphore>,
    /// Empreinte vérifiée quand le compte n'existe pas, pour répondre dans le même temps.
    decoy: OnceCell<String>,
}

impl Passwords {
    pub(crate) fn new() -> Self {
        let slots = available_parallelism().map_or(1, usize::from);
        Self {
            slots: Arc::new(Semaphore::new(slots)),
            decoy: OnceCell::new(),
        }
    }

    pub(crate) async fn hash(&self, password: String) -> Result<String> {
        let hash = self.compute(move || {
            let hash = Argon2::default().hash_password(password.as_bytes());
            hash.map(|hash| hash.to_string())
        });
        hash.await?.map_err(|error| failure(&error))
    }

    /// Vérifie un mot de passe. Sans compte, le calcul a lieu quand même.
    pub(crate) async fn verify(&self, password: String, hash: Option<String>) -> Result<bool> {
        let decoy = self
            .decoy
            .get_or_try_init(|| async { self.hash(crate::token::random()?).await });
        let decoy = decoy.await?.clone();
        let exists = hash.is_some();
        let hash = hash.unwrap_or(decoy);
        let verified = self.compute(move || {
            let hash = PasswordHash::new(&hash)?;
            Ok::<_, argon2::password_hash::phc::Error>(
                Argon2::default()
                    .verify_password(password.as_bytes(), &hash)
                    .is_ok(),
            )
        });
        Ok(verified.await?.map_err(|error| failure(&error))? && exists)
    }

    async fn compute<T: Send + 'static>(
        &self,
        work: impl FnOnce() -> T + Send + 'static,
    ) -> Result<T> {
        let slot = Arc::clone(&self.slots).acquire_owned();
        let slot = tokio::time::timeout(MAXIMUM_WAIT, slot).await;
        let slot = slot.map_err(|_| busy())?.map_err(|error| failure(&error))?;
        let result = tokio::task::spawn_blocking(move || {
            let result = work();
            drop(slot);
            result
        });
        result.await.map_err(|error| failure(&error))
    }
}

fn busy() -> Error {
    tracing::warn!("trop de mots de passe à vérifier en même temps");
    Error::new(
        ErrorKind::Unavailable,
        "trop de connexions en même temps, réessayer dans un instant",
    )
}

fn failure(cause: &dyn std::fmt::Display) -> Error {
    tracing::error!("mot de passe : {cause}");
    Error::new(ErrorKind::Internal, "erreur interne")
}

/// Exige une longueur, sans imposer de caractères particuliers.
pub(crate) fn validate(field: &str, password: &str) -> Result<()> {
    let message = if password.chars().count() < MINIMUM_CHARACTERS {
        format!("le mot de passe doit contenir au moins {MINIMUM_CHARACTERS} caractères")
    } else if password.len() > MAXIMUM_BYTES {
        format!("le mot de passe dépasse {MAXIMUM_BYTES} octets")
    } else {
        return Ok(());
    };
    Err(invalid_field(field, message))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn hache_avec_argon2id() {
        let passwords = Passwords::new();
        let hash = passwords.hash("phrase secrète".to_owned()).await.unwrap();
        assert!(
            hash.starts_with("$argon2id$v=19$m=19456,t=2,p=1$"),
            "{hash}"
        );
        assert_ne!(
            hash,
            passwords.hash("phrase secrète".to_owned()).await.unwrap()
        );
        let verify =
            async |text: &str, hash| passwords.verify(text.to_owned(), hash).await.unwrap();
        assert!(verify("phrase secrète", Some(hash.clone())).await);
        assert!(!verify("phrase secrete", Some(hash)).await);
        assert!(!verify("phrase secrète", None).await);
    }

    #[tokio::test(start_paused = true)]
    async fn refuse_au_lieu_de_faire_attendre_sans_fin() {
        let passwords = Passwords::new();
        let every = u32::try_from(passwords.slots.available_permits()).unwrap();
        let _taken = passwords.slots.acquire_many(every).await.unwrap();
        let refused = passwords.hash("phrase secrète".to_owned()).await;
        assert_eq!(refused.unwrap_err().kind, ErrorKind::Unavailable);
    }

    #[test]
    fn exige_une_longueur() {
        assert!(validate("password", "onze caract").is_err());
        assert!(validate("password", "éééééééééééé").is_ok());
        assert!(validate("password", &"a".repeat(257)).is_err());
    }
}
