//! Transactions qui traversent plusieurs modules.
//!
//! `begin_shared` est l'unique moyen d'en ouvrir une. L'outil `fw` repère cet
//! appel pour signaler le risque avant une séparation en services.
//!
//! Les étapes sont annulées par compensation. Un verrou empêche en plus deux
//! transactions de s'entremêler. Seules celles déclarées en saga perdent cette
//! isolation : leurs étapes doivent être idempotentes.

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

use tokio::runtime::Handle;
use tokio::sync::{Mutex, OwnedMutexGuard};
use uuid::Uuid;

use crate::Result;

const ATTEMPTS: u32 = 3;
const RETRY_DELAY: Duration = Duration::from_millis(100);

type Compensation = Box<dyn Fn() -> Pin<Box<dyn Future<Output = Result<()>> + Send>> + Send + Sync>;

/// Ouvre les transactions selon le déploiement choisi au câblage.
#[derive(Debug, Clone, Default)]
pub struct Transactions {
    isolation: Arc<Mutex<()>>,
    sagas: &'static [&'static str],
}

impl Transactions {
    /// Transactions isolées entre elles, dans ce processus.
    #[must_use]
    pub fn local() -> Self {
        Self::default()
    }

    /// Même verrou, sauf pour les transactions nommées, réparties entre processus.
    #[must_use]
    pub fn with_sagas(&self, names: &'static [&'static str]) -> Self {
        Self {
            isolation: Arc::clone(&self.isolation),
            sagas: names,
        }
    }

    /// Ouvre une transaction avec les modules nommés.
    pub async fn begin_shared(&self, name: &'static str, _modules: &[&str]) -> SharedTransaction {
        let guard = if self.sagas.contains(&name) {
            None
        } else {
            Some(Arc::clone(&self.isolation).lock_owned().await)
        };
        SharedTransaction {
            name,
            id: Uuid::new_v4(),
            compensations: Vec::new(),
            guard,
        }
    }
}

/// Transaction en cours.
#[must_use = "une transaction se termine par finish"]
pub struct SharedTransaction {
    name: &'static str,
    id: Uuid,
    compensations: Vec<Compensation>,
    guard: Option<OwnedMutexGuard<()>>,
}

/// Annulations restantes. Le verrou est gardé jusqu'à la dernière.
struct Undo {
    label: String,
    compensations: Vec<Compensation>,
    _guard: Option<OwnedMutexGuard<()>>,
}

impl Undo {
    async fn run(self) {
        for compensation in self.compensations.iter().rev() {
            if let Err(error) = retry(compensation).await {
                tracing::error!(
                    "transaction {} : annulation incomplète : {error}",
                    self.label
                );
            }
        }
    }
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
    /// Une transaction abandonnée avant cet appel est annulée aussi, par exemple si la personne
    /// ferme sa page au milieu.
    ///
    /// # Errors
    ///
    /// Renvoie l'erreur métier d'origine.
    pub async fn finish<T>(mut self, outcome: Result<T>) -> Result<T> {
        let undo = self.undo();
        if outcome.is_err() {
            // À part : le départ de la personne n'interrompt pas les annulations.
            let _ = tokio::spawn(undo.run()).await;
        }
        outcome
    }

    fn undo(&mut self) -> Undo {
        Undo {
            label: format!("{} {}", self.name, self.id),
            compensations: std::mem::take(&mut self.compensations),
            _guard: self.guard.take(),
        }
    }
}

impl Drop for SharedTransaction {
    fn drop(&mut self) {
        let undo = self.undo();
        if undo.compensations.is_empty() {
            return;
        }
        match Handle::try_current() {
            Ok(runtime) => {
                tracing::warn!("transaction {} abandonnée : annulation", undo.label);
                runtime.spawn(undo.run());
            }
            Err(_) => tracing::error!("transaction {} : annulation impossible", undo.label),
        }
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
        let mut transaction = Transactions::local().begin_shared("essai", &[]).await;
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
        let mut transaction = Transactions::local().begin_shared("essai", &[]).await;
        transaction.on_rollback(move || {
            let first = seen.fetch_add(1, Ordering::SeqCst) == 0;
            async move { if first { Err(failure()) } else { Ok(()) } }
        });
        let _ = transaction.finish::<()>(Err(failure())).await;
        assert_eq!(calls.load(Ordering::SeqCst), 2);
    }

    /// Un client qui coupe la connexion fait abandonner le traitement de sa requête.
    #[tokio::test]
    async fn annule_une_transaction_abandonnee() {
        let calls = Arc::new(AtomicU32::new(0));
        let seen = Arc::clone(&calls);
        let transactions = Transactions::local();
        let request = async {
            let mut transaction = transactions.begin_shared("essai", &[]).await;
            transaction.on_rollback(move || {
                let seen = Arc::clone(&seen);
                async move {
                    tokio::task::yield_now().await;
                    seen.fetch_add(1, Ordering::SeqCst);
                    Ok(())
                }
            });
            std::future::pending::<()>().await;
            transaction.finish(Ok(())).await
        };
        let cut = tokio::time::timeout(Duration::from_millis(20), request).await;
        assert!(cut.is_err());
        // La suivante attend la fin de l'annulation.
        let next = transactions.begin_shared("suivante", &[]).await;
        assert_eq!(calls.load(Ordering::SeqCst), 1);
        let _ = next.finish(Ok(())).await;
        assert_eq!(calls.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn seules_les_sagas_perdent_l_isolation() {
        let wait = Duration::from_millis(30);
        let transactions = Transactions::local();
        // Deux modules du même processus partagent le verrou.
        let other = transactions.with_sagas(&["repartie"]);
        let first = transactions.begin_shared("locale", &[]).await;
        let second = tokio::time::timeout(wait, other.begin_shared("autre", &[])).await;
        assert!(second.is_err());
        let saga = tokio::time::timeout(wait, other.begin_shared("repartie", &[])).await;
        assert!(saga.is_ok());
        let _ = first.finish(Ok(())).await;
    }
}
