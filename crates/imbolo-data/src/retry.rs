//! Règles communes aux événements et aux tâches : contenu, attente et mise de côté.

use std::time::{SystemTime, UNIX_EPOCH};

use imbolo_runtime::{Error, ErrorKind, Result};
use serde::Serialize;

/// Durée pendant laquelle un autre processus ne reprend pas une ligne réservée.
pub(crate) const LEASE: i64 = 60_000;
/// Taille acceptée par les trois bases : une colonne `TEXT` de MySQL s'arrête là.
const MAXIMUM_PAYLOAD: usize = 65_535;
const FIRST_DELAY: i64 = 1_000;
const MAXIMUM_DELAY: i64 = 300_000;
/// Refus acceptés avant de mettre une ligne de côté.
const REFUSALS: i32 = 10;

/// Millisecondes depuis 1970.
pub(crate) fn now() -> i64 {
    let elapsed = SystemTime::now().duration_since(UNIX_EPOCH);
    elapsed.map_or(0, |time| {
        i64::try_from(time.as_millis()).unwrap_or(i64::MAX)
    })
}

/// Écrit un contenu en JSON.
pub(crate) fn payload(name: &str, content: &impl Serialize) -> Result<String> {
    let text = serde_json::to_string(content).map_err(|error| {
        tracing::error!("{name} : {error}");
        Error::new(ErrorKind::Invalid, "ce contenu ne peut pas être enregistré")
    })?;
    if text.len() > MAXIMUM_PAYLOAD {
        tracing::error!("{name} : {} octets", text.len());
        return Err(Error::new(
            ErrorKind::Invalid,
            "ce contenu est trop volumineux : y mettre un identifiant plutôt que la donnée",
        ));
    }
    Ok(text)
}

/// Suite d'un échec.
pub(crate) struct Retry {
    pub refusals: i32,
    pub next_attempt: i64,
    /// Vrai si la ligne est mise de côté.
    pub is_final: bool,
}

impl Retry {
    /// Une panne finit par cesser. Un refus répété demande une correction.
    pub(crate) fn after(attempts: i32, refusals: i32, error: &Error) -> Self {
        let refusals = refusals + i32::from(error.kind != ErrorKind::Unavailable);
        Self {
            refusals,
            next_attempt: now() + delay(attempts),
            is_final: refusals >= REFUSALS,
        }
    }
}

/// Attente doublée à chaque échec, dans une limite.
fn delay(attempts: i32) -> i64 {
    let doublings = u32::try_from(attempts - 1).unwrap_or_default().min(20);
    (FIRST_DELAY << doublings).min(MAXIMUM_DELAY)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn espace_les_essais_dans_une_limite() {
        let delays = [1, 2, 3, 10, i32::MAX].map(delay);
        assert_eq!(delays, [1_000, 2_000, 4_000, 300_000, 300_000]);
    }
}
