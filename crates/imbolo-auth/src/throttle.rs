//! Frein sur les tentatives de connexion.

use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

const WINDOW: Duration = Duration::from_mins(1);
/// Taille à partir de laquelle les entrées expirées sont retirées.
const CLEANING_THRESHOLD: usize = 1024;

/// Compte les échecs par clé sur une minute.
#[derive(Default)]
pub(crate) struct Throttle(Mutex<HashMap<String, (u32, Instant)>>);

impl Throttle {
    /// Compte la tentative avant de l'examiner : des essais simultanés ne passent pas la limite.
    pub(crate) fn attempt(&self, key: &str, maximum: u32) -> bool {
        self.attempt_at(key, maximum, Instant::now())
    }

    fn attempt_at(&self, key: &str, maximum: u32, now: Instant) -> bool {
        let is_current = |start: Instant| now.duration_since(start) < WINDOW;
        let mut entries = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if entries.len() >= CLEANING_THRESHOLD {
            entries.retain(|_, (_, start)| is_current(*start));
        }
        let (count, start) = entries.entry(key.to_owned()).or_insert((0, now));
        if !is_current(*start) {
            (*count, *start) = (0, now);
        }
        *count = count.saturating_add(1);
        *count <= maximum
    }

    /// Une connexion réussie ne compte pas.
    pub(crate) fn succeed(&self, key: &str) {
        let mut entries = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((count, _)) = entries.get_mut(key) {
            *count = count.saturating_sub(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limite_les_echecs_pendant_une_minute() {
        let throttle = Throttle::default();
        let now = Instant::now();
        assert!(throttle.attempt_at("a", 2, now));
        assert!(throttle.attempt_at("a", 2, now));
        assert!(!throttle.attempt_at("a", 2, now));
        assert!(throttle.attempt_at("b", 2, now));
        assert!(throttle.attempt_at("a", 2, now + WINDOW));
    }

    #[test]
    fn une_reussite_ne_compte_pas() {
        let throttle = Throttle::default();
        for _ in 0..10 {
            assert!(throttle.attempt("a", 1));
            throttle.succeed("a");
        }
    }
}
