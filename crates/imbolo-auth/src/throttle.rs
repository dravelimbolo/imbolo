//! Frein sur les tentatives de connexion.

use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

const WINDOW: Duration = Duration::from_mins(1);
/// Taille minimale à partir de laquelle les entrées expirées sont retirées.
const CLEANING_THRESHOLD: usize = 1024;

/// Compte les échecs par clé pendant une durée.
#[derive(Default)]
pub(crate) struct Throttle(Mutex<Entries>);

#[derive(Default)]
struct Entries {
    /// Nombre d'essais et fin de la période.
    counts: HashMap<String, (u32, Instant)>,
    /// Taille du prochain nettoyage.
    threshold: usize,
}

impl Entries {
    /// Le seuil double avec ce qui reste : un afflux de clés ne fait pas tout relire à chaque essai.
    fn clean(&mut self, now: Instant) {
        if self.counts.len() >= self.threshold.max(CLEANING_THRESHOLD) {
            self.counts.retain(|_, (_, end)| now < *end);
            self.threshold = self.counts.len().saturating_mul(2);
        }
    }
}

impl Throttle {
    /// Compte la tentative avant de l'examiner : des essais simultanés ne passent pas la limite.
    pub(crate) fn attempt(&self, key: &str, maximum: u32) -> bool {
        self.attempt_within(key, maximum, WINDOW)
    }

    /// Comme [`Self::attempt`], sur une autre durée.
    pub(crate) fn attempt_within(&self, key: &str, maximum: u32, window: Duration) -> bool {
        self.attempt_at(key, maximum, window, Instant::now())
    }

    fn attempt_at(&self, key: &str, maximum: u32, window: Duration, now: Instant) -> bool {
        let mut entries = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        entries.clean(now);
        let new = (0, now + window);
        let (count, end) = entries.counts.entry(key.to_owned()).or_insert(new);
        if now >= *end {
            (*count, *end) = new;
        }
        *count = count.saturating_add(1);
        *count <= maximum
    }

    /// Une connexion réussie ne compte pas.
    pub(crate) fn succeed(&self, key: &str) {
        let mut entries = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((count, _)) = entries.counts.get_mut(key) {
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
        assert!(throttle.attempt_at("a", 2, WINDOW, now));
        assert!(throttle.attempt_at("a", 2, WINDOW, now));
        assert!(!throttle.attempt_at("a", 2, WINDOW, now));
        assert!(throttle.attempt_at("b", 2, WINDOW, now));
        assert!(throttle.attempt_at("a", 2, WINDOW, now + WINDOW));
    }

    #[test]
    fn une_reussite_ne_compte_pas() {
        let throttle = Throttle::default();
        for _ in 0..10 {
            assert!(throttle.attempt("a", 1));
            throttle.succeed("a");
        }
    }

    #[test]
    fn oublie_les_essais_expires() {
        let throttle = Throttle::default();
        let now = Instant::now();
        for client in 0..3 * CLEANING_THRESHOLD {
            throttle.attempt_at(&client.to_string(), 1, WINDOW, now);
        }
        // Un essai long, comme celui d'un code, survit au nettoyage.
        throttle.attempt_at("long", 1, WINDOW * 10, now);
        for client in 0..2 * CLEANING_THRESHOLD {
            throttle.attempt_at(&format!("b{client}"), 1, WINDOW, now + WINDOW);
        }
        assert!(throttle.0.lock().unwrap().counts.len() <= 3 * CLEANING_THRESHOLD);
        assert!(!throttle.attempt_at("long", 1, WINDOW * 10, now + WINDOW));
    }
}
