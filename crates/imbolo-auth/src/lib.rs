//! Comptes, sessions, groupes et droits.
//!
//! Le code sensible reste ici : une correction profite à toutes les applications.

mod accounts;
mod administration;
mod browser;
mod external;
mod groups;
mod http;
mod invitation;
pub mod journal;
mod password;
mod preferences;
mod second_factor;
mod store;
pub mod superuser;
mod throttle;
mod token;

pub use accounts::{Accounts, Settings};
pub use administration::MAXIMUM_PAGE;
pub use browser::{Browser, Cookies, Credentials, PasswordChange, Profile, Proof};
pub use groups::{Group, Member, Scope};
pub use http::routes;
pub use invitation::Reason;
pub use preferences::Preferences;
pub use second_factor::Enrolment;
pub use store::migrations;

pub use imbolo_runtime::access::ADMINISTRATOR;

/// Adresse du premier administrateur, créé à la première connexion.
pub const ADMIN_EMAIL_VARIABLE: &str = "FW_ADMIN_EMAIL";
/// Mot de passe du premier administrateur.
pub const ADMIN_PASSWORD_VARIABLE: &str = "FW_ADMIN_PASSWORD";
