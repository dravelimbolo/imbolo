//! Comptes, sessions et rôles.
//!
//! Le code sensible reste ici : une correction profite à toutes les applications.

mod accounts;
mod administration;
mod browser;
mod external;
mod http;
mod invitation;
mod password;
mod preferences;
mod second_factor;
mod store;
pub mod superuser;
mod throttle;
mod token;

pub use accounts::{Accounts, Settings};
pub use administration::ACCOUNTS_PER_PAGE;
pub use browser::{Browser, Cookies, Credentials, PasswordChange, Profile, Proof};
pub use http::routes;
pub use invitation::Reason;
pub use preferences::Preferences;
pub use second_factor::Enrolment;
pub use store::migrations;

/// Rôle qui gère les comptes.
pub const ADMINISTRATOR: &str = "admin";
/// Adresse du premier administrateur, créé à la première connexion.
pub const ADMIN_EMAIL_VARIABLE: &str = "FW_ADMIN_EMAIL";
/// Mot de passe du premier administrateur.
pub const ADMIN_PASSWORD_VARIABLE: &str = "FW_ADMIN_PASSWORD";
