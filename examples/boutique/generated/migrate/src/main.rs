//! Migrations de tous les modules. Fichier généré par fw, ne pas modifier.

use std::process::ExitCode;

use imbolo_data::Kind;
use imbolo_data::migration::{Migrator, cli};

#[tokio::main]
async fn main() -> ExitCode {
    cli::run(&[
        Migrator::new("auth", Kind::Sqlite, auth::migrations)
            .with_command("superuser", |database, arguments| {
                Box::pin(imbolo_auth::superuser::run(database, arguments))
            }),
        Migrator::new("catalogue", Kind::Sqlite, catalogue::migrations)
            .with_demo(|database| Box::pin(catalogue::demo::create(database))),
        Migrator::new("commandes", Kind::Sqlite, commandes::migrations),
    ])
    .await
}
