//! Briques communes aux applications : erreurs, transactions et serveur.

mod error;
#[cfg(feature = "remote")]
pub mod remote;
pub mod server;
pub mod transaction;

pub use error::{Error, ErrorKind, Result};
