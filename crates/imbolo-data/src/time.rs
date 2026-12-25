//! Colonnes de dates, identiques sur toutes les bases.
//!
//! L'heure est enregistrée en UTC dans une colonne sans fuseau : le type avec fuseau de
//! MySQL s'arrête en 2038, et celui de PostgreSQL dépend de la session.

use imbolo_runtime::time::{Date, Instant, Time};
use sea_orm::prelude::{TimeDate, TimeDateTime, TimeTime};
use time::{Duration, OffsetDateTime};

use crate::column::column;

/// Colonne d'une date.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DateColumn(Date);

/// Colonne d'une heure du jour.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeColumn(Time);

/// Colonne d'un moment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InstantColumn(Instant);

// Les années admises par `Date` et `Instant` empêchent tout dépassement.
impl From<DateColumn> for TimeDate {
    fn from(DateColumn(date): DateColumn) -> Self {
        OffsetDateTime::UNIX_EPOCH.date() + Duration::days(date.days())
    }
}

impl From<InstantColumn> for TimeDateTime {
    fn from(InstantColumn(moment): InstantColumn) -> Self {
        let moment = OffsetDateTime::UNIX_EPOCH + Duration::seconds(moment.seconds());
        Self::new(moment.date(), moment.time())
    }
}

impl From<TimeColumn> for TimeTime {
    fn from(TimeColumn(time): TimeColumn) -> Self {
        Self::MIDNIGHT + Duration::seconds(time.seconds())
    }
}

impl TryFrom<TimeTime> for TimeColumn {
    type Error = imbolo_runtime::Error;

    fn try_from(time: TimeTime) -> imbolo_runtime::Result<Self> {
        Time::from_seconds((time - TimeTime::MIDNIGHT).whole_seconds()).map(Self)
    }
}

impl TryFrom<TimeDate> for DateColumn {
    type Error = imbolo_runtime::Error;

    fn try_from(date: TimeDate) -> imbolo_runtime::Result<Self> {
        Date::from_days((date - OffsetDateTime::UNIX_EPOCH.date()).whole_days()).map(Self)
    }
}

impl TryFrom<TimeDateTime> for InstantColumn {
    type Error = imbolo_runtime::Error;

    fn try_from(moment: TimeDateTime) -> imbolo_runtime::Result<Self> {
        Instant::from_seconds(moment.assume_utc().unix_timestamp()).map(Self)
    }
}

column!(DateColumn, Date, TimeDate);
column!(InstantColumn, Instant, TimeDateTime);
column!(TimeColumn, Time, TimeTime);
