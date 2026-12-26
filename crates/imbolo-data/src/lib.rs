//! Accès aux bases de données : connexion et migrations par module.

mod column;
mod connection;
pub mod decimal;
pub mod events;
pub mod files;
pub mod join;
pub mod links;
pub mod migration;
#[cfg(feature = "mongodb")]
pub mod mongo;
mod retry;
pub mod search;
pub mod tasks;
pub mod time;
pub mod unique;

pub use connection::{
    AUTO_MIGRATE_VARIABLE, DIRECTORY_VARIABLE, DataError, Kind, connect, open, url_variable,
};
pub use sea_orm;

use imbolo_runtime::{Error, ErrorKind};
use sea_orm::{DbErr, SqlErr};

/// Traduit une erreur de base sans révéler de détail interne à l'appelant.
#[must_use]
pub fn error(cause: &DbErr) -> Error {
    if let Some(SqlErr::UniqueConstraintViolation(_)) = cause.sql_err() {
        return Error::new(ErrorKind::Conflict, "cette valeur existe déjà");
    }
    if let Some(SqlErr::ForeignKeyConstraintViolation(_)) = cause.sql_err() {
        return Error::new(ErrorKind::Conflict, "un élément lié empêche cette action");
    }
    tracing::error!("base de données : {cause}");
    Error::new(
        ErrorKind::Unavailable,
        "la base de données est momentanément indisponible",
    )
}
