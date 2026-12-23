//! Transactions qui traversent plusieurs modules.
//!
//! `begin_shared` est l'unique moyen d'en ouvrir une. L'outil `fw` repère cet
//! appel pour signaler le risque avant une séparation en services.
//!
//! Les étapes sont annulées par compensation. En mode local, un verrou empêche
//! en plus deux transactions de s'entremêler. En mode réparti, cette isolation
//! disparaît : les étapes doivent être idempotentes.

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

use tokio::sync::{Mutex, OwnedMutexGuard};
use uuid::Uuid;

use crate::Result;

const ATTEMPTS: u32 = 3;
const RETRY_DELAY: Duration = Duration::from_millis(100);

type Compensation = Box<dyn Fn() -> Pin<Box<dyn Future<Output = Result<()>> + Send>> + Send + Sync>;

/// Ouvre les transactions selon le déploiement choisi au câblage.
#[derive(Debug, Clone)]
pub struct Transactions {
    isolation: Option<Arc<Mutex<()>>>,
}

impl Transactions {
    /// Tous les modules partagent le processus : transactions isolées.
    #[must_use]
    pub fn local() -> Self {
        Self {
            isolation: Some(Arc::default()),
        }
    }

    /// Modules répartis : compensation sans isolation.
    #[must_use]
    pub fn saga() -> Self {
        Self { isolation: None }
    }

    /// Ouvre une transaction avec les modules nommés.
    pub async fn begin_shared(&self, name: &'static str, _modules: &[&str]) -> SharedTransaction {
        let guard = match &self.isolation {
            Some(lock) => Some(Arc::clone(lock).lock_owned().await),
            None => None,
        };
        SharedTransaction {
            name,
            id: Uuid::new_v4(),
            compensations: Vec::new(),
            _guard: guard,
        }
    }
}

/// Transaction en cours.
#[must_use = "une transaction se termine par finish"]
pub struct SharedTransaction {
    name: &'static str,
    id: Uuid,
    compensations: Vec<Compensation>,
    _guard: Option<OwnedMutexGuard<()>>,
}

impl SharedTransaction {
    /// Clé stable d'une étape, à transmettre pour la rendre idempotente.
    #[must_use]
    pub fn key(&self, step: &str) -> String {
        format!("{}:{step}:{}", self.name, self.id)
    }

    /// Déclare l'annulation d'une étape, avant de l'exécuter.
    ///
    /// L'annulation peut ainsi couvrir une étape dont la réponse s'est perdue.
    pub fn on_rollback<F, Fut>(&mut self, compensation: F)
    where
        F: Fn() -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<()>> + Send + 'static,
    {
        self.compensations
            .push(Box::new(move || Box::pin(compensation())));
    }

    /// Valide si le résultat est un succès, sinon annule dans l'ordre inverse.
    ///
    /// # Errors
    ///
    /// Renvoie l'erreur métier d'origine.
    pub async fn finish<T>(self, outcome: Result<T>) -> Result<T> {
        if outcome.is_err() {
            for compensation in self.compensations.iter().rev() {
                if let Err(error) = retry(compensation).await {
                    tracing::error!(
                        "transaction {} {} : annulation incomplète : {error}",
                        self.name,
                        self.id
                    );
                }
            }
        }
        outcome
    }
}

async fn retry(compensation: &Compensation) -> Result<()> {
    let mut outcome = compensation().await;
    for _ in 1..ATTEMPTS {
        if outcome.is_ok() {
            break;
        }
        tokio::time::sleep(RETRY_DELAY).await;
        outcome = compensation().await;
    }
    outcome
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex as StdMutex;
    use std::sync::atomic::{AtomicU32, Ordering};

    use super::*;
    use crate::{Error, ErrorKind};

    fn failure() -> Error {
        Error::new(ErrorKind::Conflict, "échec")
    }

    async fn run(outcome: Result<()>) -> Vec<u8> {
        let log = Arc::new(StdMutex::new(Vec::new()));
        let mut transaction = Transactions::saga().begin_shared("essai", &[]).await;
        for step in [1, 2] {
            let log = Arc::clone(&log);
            transaction.on_rollback(move || {
                log.lock().unwrap().push(step);
                async { Ok(()) }
            });
        }
        assert_eq!(transaction.finish(outcome.clone()).await, outcome);
        log.lock().unwrap().clone()
    }

    #[tokio::test]
    async fn annule_dans_l_ordre_inverse_seulement_en_cas_d_echec() {
        assert_eq!(run(Err(failure())).await, [2, 1]);
        assert!(run(Ok(())).await.is_empty());
    }

    #[tokio::test]
    async fn retente_une_annulation_en_echec() {
        let calls = Arc::new(AtomicU32::new(0));
        let seen = Arc::clone(&calls);
        let mut transaction = Transactions::saga().begin_shared("essai", &[]).await;
        transaction.on_rollback(move || {
            let first = seen.fetch_add(1, Ordering::SeqCst) == 0;
            async move { if first { Err(failure()) } else { Ok(()) } }
        });
        let _ = transaction.finish::<()>(Err(failure())).await;
        assert_eq!(calls.load(Ordering::SeqCst), 2);
    }

    #[tokio::test]
    async fn seul_le_mode_local_isole_les_transactions() {
        let wait = Duration::from_millis(30);
        for (transactions, isolated) in
            [(Transactions::local(), true), (Transactions::saga(), false)]
        {
            let first = transactions.begin_shared("premiere", &[]).await;
            let second =
                tokio::time::timeout(wait, transactions.begin_shared("seconde", &[])).await;
            assert_eq!(second.is_err(), isolated);
            let _ = first.finish(Ok(())).await;
        }
    }
}
