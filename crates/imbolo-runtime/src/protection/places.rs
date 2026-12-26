//! Places limitées, au total et pour chaque client.

use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::{Arc, Mutex, PoisonError};

/// Nombre de places, partagé par toutes les copies.
#[derive(Clone)]
pub(crate) struct Places(Arc<Shared>);

struct Shared {
    maximum: u32,
    maximum_per_client: u32,
    taken: Mutex<Taken>,
}

/// Seuls les clients présents occupent de la mémoire.
#[derive(Default)]
struct Taken {
    total: u32,
    clients: HashMap<IpAddr, u32>,
}

/// Place occupée jusqu'à son abandon.
pub(crate) struct Place {
    places: Places,
    client: IpAddr,
}

impl Places {
    pub(crate) fn new(maximum: u32, maximum_per_client: u32) -> Self {
        Self(Arc::new(Shared {
            maximum,
            maximum_per_client,
            taken: Mutex::default(),
        }))
    }

    /// Prend une place, ou `None` si toutes sont occupées.
    pub(crate) fn take(&self, client: IpAddr) -> Option<Place> {
        let mut taken = self.0.taken.lock().unwrap_or_else(PoisonError::into_inner);
        let count = taken.clients.get(&client).copied().unwrap_or_default();
        if taken.total >= self.0.maximum || count >= self.0.maximum_per_client {
            return None;
        }
        taken.total += 1;
        taken.clients.insert(client, count + 1);
        Some(Place {
            places: self.clone(),
            client,
        })
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        let taken = self.places.0.taken.lock();
        let mut taken = taken.unwrap_or_else(PoisonError::into_inner);
        taken.total -= 1;
        if let Some(count) = taken.clients.get_mut(&self.client) {
            *count -= 1;
            if *count == 0 {
                taken.clients.remove(&self.client);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limite_par_client_et_au_total() {
        let places = Places::new(3, 2);
        let [ada, bob]: [IpAddr; 2] = [[10, 0, 0, 1].into(), [10, 0, 0, 2].into()];
        let first = places.take(ada).unwrap();
        let _second = places.take(ada).unwrap();
        assert!(places.take(ada).is_none());
        let _third = places.take(bob).unwrap();
        assert!(places.take(bob).is_none());
        drop(first);
        assert!(places.take(bob).is_some());
        assert_eq!(places.0.taken.lock().unwrap().clients.len(), 2);
    }
}
