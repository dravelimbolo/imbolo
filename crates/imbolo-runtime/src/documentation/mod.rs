//! Documentation OpenAPI, produite à partir des routes.

mod document;
mod pages;
mod schemas;

pub(crate) use document::HEALTH_PATH;
pub use document::{Document, Operation};
pub use pages::Documentation;

/// Active la documentation en production, avec la valeur `1`.
pub const VARIABLE: &str = "FW_DOCUMENTATION";

/// La documentation est publiée en développement, ou sur demande explicite.
pub(crate) fn is_enabled() -> bool {
    let is_requested = std::env::var(VARIABLE).is_ok_and(|value| value == "1");
    is_requested || crate::protection::is_development()
}

#[cfg(test)]
mod tests;
