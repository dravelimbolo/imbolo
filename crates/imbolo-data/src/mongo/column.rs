//! Écriture des dates, des heures et des nombres exacts dans un document.
//!
//! Une date et une heure sont des textes, dont l'ordre est celui du temps. Un moment prend le type
//! de MongoDB. Un nombre à virgule reste un entier, comme dans les bases SQL.

use imbolo_runtime::time::{Date, Instant, Time};
use mongodb::bson::DateTime;
use serde::de::Error;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::decimal::DecimalColumn;
use crate::time::{DateColumn, InstantColumn, TimeColumn};

macro_rules! text {
    ($column:ty, $value:ty) => {
        impl Serialize for $column {
            fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                <$value>::from(*self).serialize(serializer)
            }
        }

        impl<'de> Deserialize<'de> for $column {
            fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                <$value>::deserialize(deserializer).map(Into::into)
            }
        }
    };
}

text!(DateColumn, Date);
text!(TimeColumn, Time);

impl Serialize for InstantColumn {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let seconds = Instant::from(*self).seconds();
        DateTime::from_millis(seconds * 1000).serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for InstantColumn {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let moment = DateTime::deserialize(deserializer)?.timestamp_millis();
        let moment = Instant::from_seconds(moment.div_euclid(1000));
        moment.map(Into::into).map_err(D::Error::custom)
    }
}

impl<const SCALE: u32> Serialize for DecimalColumn<SCALE> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        i64::from(*self).serialize(serializer)
    }
}

impl<'de, const SCALE: u32> Deserialize<'de> for DecimalColumn<SCALE> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        i64::deserialize(deserializer).map(Into::into)
    }
}
