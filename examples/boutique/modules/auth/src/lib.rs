//! Module auth : comptes, sessions, groupes et droits.
//!
//! Les règles sensibles viennent de `imbolo-auth`. Les choix de l'application se font ici.

mod pages;

mod permissions;

use std::sync::Arc;

use async_trait::async_trait;
use auth_contract::{Auth, Deed, Identity};
use imbolo_auth::{Accounts, Settings};
use imbolo_data::migration::Migrations;
use imbolo_data::sea_orm::DatabaseConnection;
use imbolo_runtime::Result;
use imbolo_runtime::access::Routes;

/// Ce que le module fournit au câblage.
pub struct Module {
    pub routes: Routes,
    pub contract: Arc<dyn Auth>,
}

/// Assemble le module.
#[must_use]
pub fn build(database: DatabaseConnection) -> Module {
    let accounts = Arc::new(Accounts::new(database, settings()));
    Module {
        routes: imbolo_auth::routes(Arc::clone(&accounts))
            .merge(pages::routes(Arc::clone(&accounts))),
        contract: Arc::new(LocalAuth(accounts)),
    }
}

/// Réglages des comptes, à adapter à l'application.
fn settings() -> Settings {
    Settings {
        // Fermé, seul un administrateur crée des comptes. Ouvert, chacun peut s'inscrire.
        open_registration: false,
        issuer: "Application",
        permissions: permissions::ALL,
        ..Settings::default()
    }
}

/// Migrations du module, dans leur ordre d'application.
#[must_use]
pub fn migrations() -> Migrations {
    imbolo_auth::migrations()
}

struct LocalAuth(Arc<Accounts>);

#[async_trait]
impl Auth for LocalAuth {
    async fn authenticate(&self, token: String) -> Result<Identity> {
        self.0.authenticate(&token).await
    }

    async fn note(&self, author: i64, deed: Deed) -> Result<()> {
        self.0.note(author, deed).await
    }
}
