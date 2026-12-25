//! Dates et heures : enregistrées en UTC, affichées dans le fuseau du projet.
//!
//! ```
//! use imbolo_runtime::time::{Instant, Zone};
//!
//! let start: Instant = "2026-07-14T09:30:00+02:00".parse()?;
//! assert_eq!(start.to_string(), "2026-07-14T07:30:00Z");
//! assert_eq!(Zone::named("Europe/Paris")?.input(start), "2026-07-14T09:30");
//! # Ok::<(), imbolo_runtime::Error>(())
//! ```

use std::fmt::{self, Display, Formatter};
use std::str::FromStr;

use axum::Extension;
use axum::http::{Extensions, HeaderMap};
pub use jiff;
use jiff::civil::{self, DateTime};
use jiff::tz::TimeZone;
use jiff::{SignedDuration, Timestamp};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::access::cookie;
use crate::{Error, ErrorKind, Result};

/// Cookie qui retient le fuseau choisi par la personne. Il ne contient rien de secret.
pub const COOKIE: &str = "fuseau";

/// Régions des fuseaux proposés. Les autres noms sont d'anciens synonymes.
const REGIONS: [&str; 10] = [
    "Africa",
    "America",
    "Antarctica",
    "Arctic",
    "Asia",
    "Atlantic",
    "Australia",
    "Europe",
    "Indian",
    "Pacific",
];

/// Années que toutes les bases enregistrent.
const YEARS: std::ops::RangeInclusive<i16> = 1000..=9999;

/// Explication d'une date refusée.
const DATE: &str = "écrire une date comme 2026-07-14";
/// Explication d'une heure du jour refusée.
const TIME: &str = "écrire une heure comme 09:30";
/// Explication d'un moment refusé.
const INSTANT: &str = "écrire une heure avec son fuseau, comme 2026-07-14T09:30:00+02:00";
/// Le navigateur envoie sans fuseau une heure qu'il ne peut pas convertir.
const LOCAL: &str = "heure sans fuseau, ou supprimée ou répétée par un changement d'heure ; écrire par exemple 2026-07-14T09:30:00+02:00";
const CLOCK_CHANGE: &str = "cette heure est supprimée ou répétée par un changement d'heure";

fn invalid(message: &str) -> Error {
    Error::new(ErrorKind::Invalid, message)
}

/// Jour du calendrier, sans fuseau : une naissance, une échéance.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, ToSchema,
)]
#[serde(try_from = "String", into = "String")]
#[schema(value_type = String, format = Date, examples("2026-07-14"))]
pub struct Date(civil::Date);

/// Moment précis, identique dans tous les fuseaux, à la seconde près.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, ToSchema,
)]
#[serde(try_from = "String", into = "String")]
#[schema(value_type = String, format = DateTime, examples("2026-07-14T07:30:00Z"))]
pub struct Instant(Timestamp);

/// Heure d'une journée, sans date ni fuseau : une ouverture, un départ.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, ToSchema,
)]
#[serde(try_from = "String", into = "String")]
#[schema(value_type = String, examples("09:30"))]
pub struct Time(civil::Time);

impl Date {
    /// Valeur de `jiff`, pour les calculs.
    #[must_use]
    pub const fn get(self) -> civil::Date {
        self.0
    }

    /// Jours écoulés depuis le 1er janvier 1970.
    #[must_use]
    pub fn days(self) -> i64 {
        let start = Timestamp::UNIX_EPOCH.to_zoned(TimeZone::UTC).date();
        self.0.duration_since(start).as_hours() / 24
    }

    /// Date située à ce nombre de jours du 1er janvier 1970.
    ///
    /// # Errors
    ///
    /// Renvoie une erreur si aucune base ne peut l'enregistrer.
    pub fn from_days(days: i64) -> Result<Self> {
        let start = Timestamp::UNIX_EPOCH.to_zoned(TimeZone::UTC).date();
        let days = days.checked_mul(24).map(SignedDuration::from_hours);
        let date = days.and_then(|days| start.checked_add(days).ok());
        date.ok_or_else(|| invalid(DATE))?.try_into()
    }
}

impl Time {
    /// Valeur de `jiff`, pour les calculs.
    #[must_use]
    pub const fn get(self) -> civil::Time {
        self.0
    }

    /// Secondes écoulées depuis minuit.
    #[must_use]
    pub fn seconds(self) -> i64 {
        self.0.duration_since(civil::Time::midnight()).as_secs()
    }

    /// Heure située à ce nombre de secondes de minuit.
    ///
    /// # Errors
    ///
    /// Renvoie une erreur si la journée est dépassée.
    pub fn from_seconds(seconds: i64) -> Result<Self> {
        let time = civil::Time::midnight().checked_add(SignedDuration::from_secs(seconds));
        time.map(Self).map_err(|_| invalid(TIME))
    }
}

impl Instant {
    /// Moment présent.
    #[must_use]
    pub fn now() -> Self {
        let now = Timestamp::now();
        // Comme à l'enregistrement, sans fraction de seconde.
        Self(Timestamp::from_second(now.as_second()).unwrap_or(now))
    }

    /// Valeur de `jiff`, pour les calculs.
    #[must_use]
    pub const fn get(self) -> Timestamp {
        self.0
    }

    /// Secondes écoulées depuis le 1er janvier 1970, en UTC.
    #[must_use]
    pub fn seconds(self) -> i64 {
        self.0.as_second()
    }

    /// Moment situé à ce nombre de secondes du 1er janvier 1970, en UTC.
    ///
    /// # Errors
    ///
    /// Renvoie une erreur si aucune base ne peut l'enregistrer.
    pub fn from_seconds(seconds: i64) -> Result<Self> {
        let moment = Timestamp::from_second(seconds);
        moment.map_err(|_| invalid(INSTANT))?.try_into()
    }
}

impl TryFrom<civil::Date> for Date {
    type Error = Error;

    fn try_from(date: civil::Date) -> Result<Self> {
        let is_kept = YEARS.contains(&date.year());
        is_kept.then_some(Self(date)).ok_or_else(|| invalid(DATE))
    }
}

impl TryFrom<Timestamp> for Instant {
    type Error = Error;

    /// Retire les fractions de seconde, que les bases arrondissent différemment.
    fn try_from(moment: Timestamp) -> Result<Self> {
        let year = moment.to_zoned(TimeZone::UTC).year();
        let whole = Timestamp::from_second(moment.as_second()).ok();
        let whole = whole.filter(|_| YEARS.contains(&year));
        whole.map(Self).ok_or_else(|| invalid(INSTANT))
    }
}

impl FromStr for Date {
    type Err = Error;

    fn from_str(text: &str) -> Result<Self> {
        // `jiff` accepterait aussi une heure, qui serait perdue sans avertir.
        let is_date = text.len() == "2026-07-14".len();
        let date = text.parse::<civil::Date>().ok().filter(|_| is_date);
        date.ok_or_else(|| invalid(DATE))?.try_into()
    }
}

impl FromStr for Time {
    type Err = Error;

    /// Accepte `09:30` et `09:30:15`, comme un navigateur les envoie.
    fn from_str(text: &str) -> Result<Self> {
        let is_time = ["09:30".len(), "09:30:15".len()].contains(&text.len())
            && text
                .bytes()
                .all(|byte| byte.is_ascii_digit() || byte == b':');
        let time = text.parse::<civil::Time>().ok().filter(|_| is_time);
        // `jiff` lit une seconde ajoutée, 23:59:60, comme la précédente.
        let time = time.filter(|_| !text.ends_with(":60"));
        time.map(Self).ok_or_else(|| invalid(TIME))
    }
}

impl FromStr for Instant {
    type Err = Error;

    fn from_str(text: &str) -> Result<Self> {
        let moment = text.parse::<Timestamp>().map_err(|_| {
            let is_local = text.contains('T') && text.parse::<DateTime>().is_ok();
            invalid(if is_local { LOCAL } else { INSTANT })
        });
        moment?.try_into()
    }
}

impl Display for Date {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        self.0.fmt(formatter)
    }
}

impl Display for Time {
    /// Sans secondes, le navigateur ne les demande pas.
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        let format = if self.0.second() == 0 {
            "%H:%M"
        } else {
            "%H:%M:%S"
        };
        self.0.strftime(format).fmt(formatter)
    }
}

impl Display for Instant {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        self.0.fmt(formatter)
    }
}

impl TryFrom<String> for Date {
    type Error = Error;

    fn try_from(text: String) -> Result<Self> {
        text.parse()
    }
}

impl TryFrom<String> for Time {
    type Error = Error;

    fn try_from(text: String) -> Result<Self> {
        text.parse()
    }
}

impl From<Time> for String {
    fn from(time: Time) -> Self {
        time.to_string()
    }
}

impl TryFrom<String> for Instant {
    type Error = Error;

    fn try_from(text: String) -> Result<Self> {
        text.parse()
    }
}

impl From<Date> for String {
    fn from(date: Date) -> Self {
        date.to_string()
    }
}

impl From<Instant> for String {
    fn from(moment: Instant) -> Self {
        moment.to_string()
    }
}

/// Reconnaît, parmi les erreurs de lecture, celles qu'une personne peut comprendre.
pub(crate) fn explanation(error: &str) -> Option<&'static str> {
    [DATE, TIME, INSTANT, LOCAL]
        .into_iter()
        .find(|message| error.starts_with(message))
}

/// Fuseau dans lequel les pages montrent et lisent les heures.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Zone(TimeZone);

impl Default for Zone {
    fn default() -> Self {
        Self(TimeZone::UTC)
    }
}

impl Zone {
    /// Fuseau de ce nom, comme `Europe/Paris`.
    ///
    /// # Errors
    ///
    /// Renvoie une erreur si le nom est inconnu.
    pub fn named(name: &str) -> Result<Self> {
        let zone = TimeZone::get(name);
        zone.map(Self)
            .map_err(|_| Error::new(ErrorKind::Internal, format!("fuseau inconnu : {name}")))
    }

    /// Fuseau d'un processus, à placer sur ses routes.
    ///
    /// # Errors
    ///
    /// Renvoie une erreur si le nom est inconnu.
    pub fn layer(name: &str) -> std::io::Result<Extension<Self>> {
        Self::named(name)
            .map(Extension)
            .map_err(std::io::Error::other)
    }

    /// Fuseau d'une demande : celui de la personne, sinon celui du projet.
    pub(crate) fn of(headers: &HeaderMap, extensions: &Extensions) -> Self {
        let chosen = cookie::find(headers, COOKIE).and_then(|name| Self::named(&name).ok());
        chosen
            .or_else(|| extensions.get::<Self>().cloned())
            .unwrap_or_default()
    }

    /// Noms à proposer à une personne, dans l'ordre alphabétique.
    #[must_use]
    pub fn names() -> Vec<String> {
        let names = jiff::tz::db().available().map(|name| name.to_string());
        let is_offered = |name: &String| {
            let region = name.split_once('/').map(|(region, _)| region);
            name == "UTC" || region.is_some_and(|region| REGIONS.contains(&region))
        };
        let mut names: Vec<_> = names.filter(is_offered).collect();
        names.sort();
        names.dedup();
        names
    }

    /// Nom du fuseau.
    #[must_use]
    pub fn name(&self) -> &str {
        self.0.iana_name().unwrap_or("UTC")
    }

    /// Aide placée sous une saisie d'heure.
    #[must_use]
    pub fn help(&self) -> String {
        format!("Fuseau : {}", self.name())
    }

    /// Heure locale de ce moment.
    #[must_use]
    pub fn local(&self, moment: Instant) -> jiff::Zoned {
        moment.0.to_zoned(self.0.clone())
    }

    /// Valeur d'une saisie `datetime-local`.
    #[must_use]
    pub fn input(&self, moment: Instant) -> String {
        let local = self.local(moment).datetime();
        // Sans secondes, le navigateur ne les demande pas.
        let format = if local.second() == 0 {
            "%Y-%m-%dT%H:%M"
        } else {
            "%Y-%m-%dT%H:%M:%S"
        };
        local.strftime(format).to_string()
    }

    /// Lit une saisie `datetime-local`. `None` si le texte n'a pas cette forme.
    pub(crate) fn read(&self, text: &str) -> Option<std::result::Result<Instant, &'static str>> {
        // Un fuseau écrit dans le texte serait ignoré par `DateTime`.
        let is_local = text.contains('T') && !text.contains(['Z', 'z', '+', '[']);
        let local = text.parse::<DateTime>().ok().filter(|_| is_local)?;
        let found = self.0.to_ambiguous_zoned(local).unambiguous();
        Some(match found {
            Ok(moment) => moment.timestamp().try_into().map_err(|_| INSTANT),
            Err(_) => Err(CLOCK_CHANGE),
        })
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    #[test]
    fn prefere_le_fuseau_de_la_personne() {
        let mut extensions = Extensions::new();
        let mut headers = HeaderMap::new();
        assert_eq!(Zone::of(&headers, &extensions).name(), "UTC");
        extensions.insert(paris());
        for (cookie, expected) in [
            ("fuseau=Asia/Tokyo", "Asia/Tokyo"),
            ("fuseau=../../etc/passwd", "Europe/Paris"),
            ("fuseau=", "Europe/Paris"),
        ] {
            headers.insert("cookie", cookie.parse().unwrap());
            assert_eq!(Zone::of(&headers, &extensions).name(), expected);
        }
    }

    #[test]
    fn propose_des_fuseaux_connus() {
        let names = Zone::names();
        for name in ["UTC", "Europe/Paris", "Africa/Libreville"] {
            assert!(names.iter().any(|found| found == name), "{name}");
        }
        assert!(names.iter().all(|name| Zone::named(name).is_ok()));
    }

    fn paris() -> Zone {
        Zone::named("Europe/Paris").unwrap()
    }

    #[test]
    fn lit_et_ecrit_les_valeurs_de_l_api() {
        for (text, kept) in [
            ("2026-07-14T09:30:00+02:00", "2026-07-14T07:30:00Z"),
            ("2026-07-14T07:30:00.999Z", "2026-07-14T07:30:00Z"),
            ("9999-12-30T21:59:59Z", "9999-12-30T21:59:59Z"),
        ] {
            assert_eq!(text.parse::<Instant>().unwrap().to_string(), kept);
        }
        let local = "2026-07-14T09:30".parse::<Instant>();
        assert_eq!(local.unwrap_err().message, LOCAL);
        for text in ["2026-07-14", "0999-01-01T00:00:00Z", ""] {
            assert_eq!(
                text.parse::<Instant>().unwrap_err().message,
                INSTANT,
                "{text}"
            );
        }
        assert_eq!(
            "2024-02-29".parse::<Date>().unwrap().to_string(),
            "2024-02-29"
        );
        for text in [
            "2026-02-29",
            "14/07/2026",
            "2026-07-14T09:30:00",
            "0999-12-31",
            "",
        ] {
            assert_eq!(text.parse::<Date>().unwrap_err().message, DATE, "{text}");
        }
    }

    #[test]
    fn lit_une_heure_du_jour() {
        for (text, seconds) in [("00:00", 0), ("09:30", 34_200), ("23:59:59", 86_399)] {
            let time: Time = text.parse().unwrap();
            assert_eq!((time.to_string().as_str(), time.seconds()), (text, seconds));
            assert_eq!(Time::from_seconds(seconds).unwrap(), time);
        }
        assert_eq!("09:30:00".parse::<Time>().unwrap().to_string(), "09:30");
        for text in [
            "", "9:30", "24:00", "09:60", "23:59:60", "0930", "09:30Z", "09-30",
        ] {
            assert_eq!(text.parse::<Time>().unwrap_err().message, TIME, "{text}");
        }
        for seconds in [-1, 86_400] {
            assert!(Time::from_seconds(seconds).is_err());
        }
    }

    #[test]
    fn suit_l_heure_d_ete_et_d_hiver() {
        for (local, utc) in [
            ("2026-07-14T09:30", "2026-07-14T07:30:00Z"),
            ("2026-12-23T09:30:07", "2026-12-23T08:30:07Z"),
        ] {
            let moment = paris().read(local).unwrap().unwrap();
            assert_eq!(moment.to_string(), utc);
            assert_eq!(paris().input(moment), local);
        }
    }

    #[test]
    fn refuse_une_heure_supprimee_ou_repetee() {
        for text in ["2026-03-29T02:30", "2026-10-25T02:30"] {
            assert_eq!(paris().read(text), Some(Err(CLOCK_CHANGE)), "{text}");
        }
        for text in [
            "2026-07-14",
            "2026-07-14T09:30+02:00",
            "2026-07-14T09:30Z",
            "a",
        ] {
            assert_eq!(paris().read(text), None, "{text}");
        }
    }

    #[test]
    fn nomme_le_fuseau() {
        assert!(Zone::named("Europe/Pari").is_err());
        assert_eq!(
            (paris().name(), Zone::default().name()),
            ("Europe/Paris", "UTC")
        );
    }
}
