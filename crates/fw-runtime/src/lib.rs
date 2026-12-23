//! Briques communes aux applications : erreurs, transactions et serveur.

mod error;
pub mod server;
pub mod transaction;

pub use error::{Error, ErrorKind, Result};
