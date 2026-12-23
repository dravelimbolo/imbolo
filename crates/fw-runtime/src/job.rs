//! Travaux faits en dehors d'une demande : tâches de fond et tâches planifiées.

use std::fmt;

use async_trait::async_trait;
pub use jiff::civil::Weekday;
use jiff::civil::{Date, Time};
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::Result;
use crate::time::{Instant, Zone};

/// Travail à faire plus tard.
///
/// Son contenu attend en clair dans la base : y mettre un identifiant, jamais un secret.
pub trait Job: Serialize + DeserializeOwned + Send + Sync + 'static {
    /// Nom stable, précédé de celui du module, par exemple `catalogue.exporter`.
    const NAME: &'static str;
}

/// Essai en cours.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Attempt {
    /// Identifiant du travail, le même à chaque essai.
    pub id: i64,
    /// Numéro de l'essai, à partir de 1.
    pub number: i32,
}

/// Fait un type de travail.
#[async_trait]
pub trait Worker<J: Job>: Send + Sync + 'static {
    /// Fait le travail. Une erreur le fait recommencer plus tard.
    ///
    /// Un arrêt au mauvais moment peut le faire recommencer aussi : deux essais
    /// du même travail doivent donner le même résultat.
    async fn run(&self, job: J, attempt: Attempt) -> Result<()>;
}

/// Moments auxquels un travail recommence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Schedule {
    rule: Rule,
    zone: Zone,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Rule {
    /// Période en secondes, comptée depuis 1970.
    Every(i64),
    /// Heure de chaque jour, ou d'un seul jour de la semaine.
    At(Option<Weekday>, Time),
}

impl Schedule {
    /// Toutes les `minutes`, à des moments ronds : toutes les 15 minutes part à 0, 15, 30 et 45.
    ///
    /// # Panics
    ///
    /// Interrompt le démarrage si la période est nulle.
    #[must_use]
    pub fn every_minutes(minutes: u32) -> Self {
        assert!(minutes > 0, "une période dure au moins une minute");
        Self::new(Rule::Every(i64::from(minutes) * 60))
    }

    /// Chaque jour à cette heure, en UTC sauf avec [`Schedule::zone`].
    ///
    /// # Panics
    ///
    /// Interrompt le démarrage si l'heure n'existe pas.
    #[must_use]
    pub fn daily(hour: i8, minute: i8) -> Self {
        Self::new(Rule::At(None, time(hour, minute)))
    }

    /// Chaque semaine ce jour et à cette heure, en UTC sauf avec [`Schedule::zone`].
    ///
    /// # Panics
    ///
    /// Interrompt le démarrage si l'heure n'existe pas.
    #[must_use]
    pub fn weekly(day: Weekday, hour: i8, minute: i8) -> Self {
        Self::new(Rule::At(Some(day), time(hour, minute)))
    }

    /// Fuseau de l'heure donnée, comme `Europe/Paris`.
    ///
    /// # Panics
    ///
    /// Interrompt le démarrage si le fuseau est inconnu.
    #[must_use]
    pub fn zone(mut self, name: &str) -> Self {
        self.zone = Zone::named(name).unwrap_or_else(|error| panic!("{error}"));
        self
    }

    fn new(rule: Rule) -> Self {
        Self {
            rule,
            zone: Zone::default(),
        }
    }

    /// Premier moment prévu après celui-ci.
    ///
    /// Une heure sautée au changement d'heure est décalée. Une heure répétée ne compte qu'une fois.
    #[must_use]
    pub fn next_after(&self, moment: Instant) -> Instant {
        let next = match self.rule {
            Rule::Every(period) => {
                let count = moment.seconds().div_euclid(period) + 1;
                Instant::from_seconds(count * period).ok()
            }
            Rule::At(day, time) => {
                let first = self.zone.local(moment).date();
                let mut dates = std::iter::successors(Some(first), |date| date.tomorrow().ok());
                // Le même jour de la semaine suivante est le plus éloigné.
                dates.by_ref().take(9).find_map(|date| {
                    let is_expected = day.is_none_or(|day| date.weekday() == day);
                    let found = self.at(date, time).filter(|next| *next > moment);
                    found.filter(|_| is_expected)
                })
            }
        };
        next.unwrap_or(moment)
    }

    fn at(&self, date: Date, time: Time) -> Option<Instant> {
        let local = date.to_datetime(time);
        let moment = local.in_tz(self.zone.name()).ok()?;
        moment.timestamp().try_into().ok()
    }
}

/// Texte enregistré pour reconnaître une planification modifiée.
impl fmt::Display for Schedule {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.rule {
            Rule::Every(period) => write!(formatter, "{} min", period / 60),
            Rule::At(day, time) => {
                if let Some(day) = day {
                    write!(formatter, "{day:?} ")?;
                }
                write!(formatter, "{} {}", time.strftime("%H:%M"), self.zone.name())
            }
        }
    }
}

fn time(hour: i8, minute: i8) -> Time {
    Time::new(hour, minute, 0, 0).unwrap_or_else(|_| panic!("heure inconnue : {hour}:{minute}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn moment(text: &str) -> Instant {
        text.parse::<jiff::Timestamp>().unwrap().try_into().unwrap()
    }

    fn follows(schedule: &Schedule, moments: &[&str]) {
        for pair in moments.windows(2) {
            assert_eq!(schedule.next_after(moment(pair[0])), moment(pair[1]));
        }
    }

    #[test]
    fn suit_une_periode_a_des_moments_ronds() {
        let schedule = Schedule::every_minutes(15);
        follows(
            &schedule,
            &[
                "2026-07-14T07:31:12Z",
                "2026-07-14T07:45:00Z",
                "2026-07-14T08:00:00Z",
            ],
        );
        assert_eq!(schedule.to_string(), "15 min");
    }

    #[test]
    fn suit_l_heure_locale() {
        let schedule = Schedule::daily(3, 0).zone("Europe/Paris");
        follows(
            &schedule,
            &[
                "2026-10-23T22:00:00Z",
                "2026-10-24T01:00:00Z",
                // L'heure d'hiver commence cette nuit-là.
                "2026-10-25T02:00:00Z",
                "2026-10-26T02:00:00Z",
            ],
        );
        assert_eq!(schedule.to_string(), "03:00 Europe/Paris");
    }

    #[test]
    fn ne_saute_ni_ne_repete_une_heure_ambigue() {
        let schedule = Schedule::daily(2, 30).zone("Europe/Paris");
        // 2 h 30 n'existe pas le 29 mars : 3 h 30 la remplace.
        follows(
            &schedule,
            &[
                "2026-03-28T01:30:00Z",
                "2026-03-29T01:30:00Z",
                "2026-03-30T00:30:00Z",
            ],
        );
        // 2 h 30 existe deux fois le 25 octobre : seule la première compte.
        follows(
            &schedule,
            &[
                "2026-10-24T00:30:00Z",
                "2026-10-25T00:30:00Z",
                "2026-10-26T01:30:00Z",
            ],
        );
    }

    #[test]
    fn suit_un_jour_de_la_semaine() {
        let schedule = Schedule::weekly(Weekday::Monday, 8, 5);
        follows(
            &schedule,
            &[
                "2026-12-21T08:04:59Z",
                "2026-12-21T08:05:00Z",
                "2026-12-28T08:05:00Z",
            ],
        );
        assert_eq!(schedule.to_string(), "Monday 08:05 UTC");
    }

    #[test]
    #[should_panic(expected = "heure inconnue : 24:0")]
    fn refuse_une_heure_inconnue() {
        let _ = Schedule::daily(24, 0);
    }
}
