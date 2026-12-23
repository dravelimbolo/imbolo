//! Commande `fw add`.

use std::process::ExitCode;

use clap::Subcommand;
use fw_manifest::Database;

use crate::project::Project;

#[derive(Debug, Subcommand)]
pub enum Addition {
    /// Comptes, sessions et rôles
    Auth,
}

pub fn run(project: &Project, addition: &Addition) -> anyhow::Result<ExitCode> {
    let database = project.manifest.defaults().database;
    let database = database.unwrap_or(Database::Sqlite);
    let files = match addition {
        Addition::Auth => fw_scaffold::auth::add(&project.root, &project.manifest, database)?,
    };
    for file in files {
        println!("{}", file.display());
    }
    println!(
        "\nComptes disponibles sur /auth/inscription et /auth/connexion\n\
         Préparer la base : fw migrate\n\
         Premier administrateur : définir FW_ADMIN_EMAIL et FW_ADMIN_PASSWORD, puis se connecter"
    );
    Ok(ExitCode::SUCCESS)
}
