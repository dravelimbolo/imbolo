//! Briques communes aux applications : erreurs, transactions et serveur.

pub mod access;
#[cfg(feature = "cache")]
pub mod cache;
pub mod decimal;
pub mod documentation;
mod error;
pub mod event;
pub mod file;
pub mod input;
pub mod job;
pub mod journal;
pub mod language;
mod metrics;
pub mod page;
pub mod protection;
#[cfg(feature = "remote")]
pub mod remote;
pub mod rule;
pub mod server;
pub mod socket;
pub mod time;
#[cfg(feature = "remote")]
mod tls;
mod token;
pub mod transaction;

pub use error::{Error, ErrorKind, Result};
pub use token::{TOKEN_VARIABLE, Token};
/// Descriptions des types, pour la documentation.
pub use utoipa;
