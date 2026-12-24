//! Évolution de l'architecture d'un projet.
//!
//! Toute transformation se déroule dans un espace de travail Git séparé. Le
//! dossier du développeur ne change qu'après une vérification réussie.

mod apply;
mod cargo;
mod error;
mod git;
mod hexagonal;
mod launch;
mod modularize;
mod plan;
mod report;
mod rewrite;
mod rollback;
mod sources;
mod templates;
mod verify;

pub use apply::{Applied, apply};
pub use error::EvolveError;
pub use launch::{Administrator, Mode, Running, launch};
pub use plan::{Decision, Plan, PlanError, RemoteCall, Request};
pub use rollback::{RolledBack, rollback};
pub use sources::Sources;
pub use templates::locate as locate_templates;
pub use verify::{build, target_directory, verify};
