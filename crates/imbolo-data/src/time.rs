//! Colonnes de dates, identiques sur toutes les bases.
//!
//! L'heure est enregistrée en UTC dans une colonne sans fuseau : le type avec fuseau de
//! MySQL s'arrête en 2038, et celui de PostgreSQL dépend de la session.

use imbolo_runtime::time::{Date, Instant};
use sea_orm::prelude::{TimeDate, TimeDateTime};
use sea_orm::sea_query::{ArrayType, ColumnType, Nullable, ValueType, ValueTypeErr};
use sea_orm::{ColIdx, DbErr, QueryResult, TryGetError, TryGetable, Value};
use time::{Duration, OffsetDateTime};

/// Colonne d'une date.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DateColumn(Date);

/// Colonne d'une heure.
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

/// Relie une colonne au type que SeaORM connaît déjà.
macro_rules! column {
    ($column:ident, $value:ident, $stored:ident) => {
        impl From<$value> for $column {
            fn from(value: $value) -> Self {
                Self(value)
            }
        }

        impl From<$column> for $value {
            fn from(column: $column) -> Self {
                column.0
            }
        }

        impl From<$column> for Value {
            fn from(column: $column) -> Self {
                $stored::from(column).into()
            }
        }

        impl TryGetable for $column {
            fn try_get_by<I: ColIdx>(row: &QueryResult, index: I) -> Result<Self, TryGetError> {
                let stored = $stored::try_get_by(row, index)?;
                stored.try_into().map_err(|_| {
                    DbErr::Type(format!("date enregistrée illisible : {stored}")).into()
                })
            }
        }

        impl ValueType for $column {
            fn try_from(value: Value) -> Result<Self, ValueTypeErr> {
                let stored = <$stored as ValueType>::try_from(value)?;
                stored.try_into().map_err(|_| ValueTypeErr)
            }

            fn type_name() -> String {
                stringify!($column).to_owned()
            }

            fn array_type() -> ArrayType {
                <$stored as ValueType>::array_type()
            }

            fn column_type() -> ColumnType {
                <$stored as ValueType>::column_type()
            }
        }

        impl Nullable for $column {
            fn null() -> Value {
                $stored::null()
            }
        }
    };
}

column!(DateColumn, Date, TimeDate);
column!(InstantColumn, Instant, TimeDateTime);
