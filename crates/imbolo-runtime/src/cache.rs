//! Résultats gardés en mémoire, pour éviter de refaire un calcul long.
//!
//! Rien n'est gardé sans demande explicite. Chaque processus a ses propres valeurs.

use std::future::Future;
use std::hash::Hash;
use std::sync::Arc;
use std::time::Duration;

use crate::Result;

/// Valeurs gardées pendant une durée limitée. Le copier partage les mêmes valeurs.
///
/// Si une valeur dépend de la personne, sa clé contient l'identifiant de cette personne.
#[derive(Clone)]
pub struct Cache<K, V>(moka::future::Cache<K, V>);

impl<K, V> Cache<K, V>
where
    K: Hash + Eq + Send + Sync + 'static,
    V: Clone + Send + Sync + 'static,
{
    /// Garde `capacity` valeurs au plus, chacune pendant `duration` au plus.
    ///
    /// Les moins utiles partent en premier quand la place manque.
    #[must_use]
    pub fn new(capacity: u64, duration: Duration) -> Self {
        let cache = moka::future::Cache::builder()
            .max_capacity(capacity)
            .time_to_live(duration);
        Self(cache.build())
    }

    /// Rend la valeur gardée, ou celle de `load`.
    ///
    /// Plusieurs demandes simultanées de la même clé attendent un seul calcul.
    ///
    /// # Errors
    ///
    /// Renvoie l'erreur de `load`. Elle n'est pas gardée : la demande suivante recommence.
    pub async fn read(&self, key: K, load: impl Future<Output = Result<V>>) -> Result<V> {
        let value = self.0.try_get_with(key, load).await;
        value.map_err(Arc::unwrap_or_clone)
    }

    /// Oublie une valeur. À appeler après avoir modifié la donnée.
    pub async fn remove(&self, key: &K) {
        self.0.invalidate(key).await;
    }

    /// Oublie toutes les valeurs.
    pub fn clear(&self) {
        self.0.invalidate_all();
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU32, Ordering};

    use super::*;
    use crate::{Error, ErrorKind};

    const LONG: Duration = Duration::from_secs(60);

    /// Compte ses calculs et rend leur numéro.
    struct Source(AtomicU32);

    impl Source {
        async fn load(&self) -> Result<u32> {
            tokio::time::sleep(Duration::from_millis(20)).await;
            Ok(self.0.fetch_add(1, Ordering::SeqCst) + 1)
        }
    }

    #[tokio::test]
    async fn calcule_une_fois_pour_plusieurs_demandes() {
        let (cache, source) = (Cache::new(10, LONG), Source(AtomicU32::new(0)));
        let read = || cache.read("total", source.load());
        assert_eq!(tokio::join!(read(), read()), (Ok(1), Ok(1)));
        assert_eq!(read().await, Ok(1));
        assert_eq!(cache.read("autre", source.load()).await, Ok(2));

        cache.remove(&"total").await;
        assert_eq!(read().await, Ok(3));
        cache.clear();
        assert_eq!(read().await, Ok(4));
    }

    #[tokio::test]
    async fn oublie_une_valeur_ancienne() {
        let cache = Cache::new(10, Duration::from_millis(50));
        let source = Source(AtomicU32::new(0));
        assert_eq!(cache.read((), source.load()).await, Ok(1));
        tokio::time::sleep(Duration::from_millis(80)).await;
        assert_eq!(cache.read((), source.load()).await, Ok(2));
    }

    #[tokio::test]
    async fn ne_garde_pas_une_erreur() {
        let cache = Cache::new(10, LONG);
        let failure = Error::new(ErrorKind::Unavailable, "service absent");
        let failed = cache.read(1, async { Err(failure.clone()) }).await;
        assert_eq!(failed, Err(failure));
        assert_eq!(cache.read(1, async { Ok(7) }).await, Ok(7));
    }
}
