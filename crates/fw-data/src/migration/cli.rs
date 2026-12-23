//! Programme de migration, compilé dans chaque projet et piloté par `fw migrate`.

use std::env;
use std::process::ExitCode;

use sea_orm::DbErr;

use super::Migrator;
use crate::{DataError, connect};

/// Échec d'une migration, avec le module concerné.
#[derive(Debug, thiserror::Error)]
enum Failure {
    #[error("usage : migrate <up|status|down> [module] [étapes]")]
    Usage,
    #[error("le module « {0} » n'a pas de migration")]
    UnknownModule(String),
    #[error(transparent)]
    Connection(#[from] DataError),
    #[error("{module} : {source}")]
    Migration { module: String, source: DbErr },
}

/// Exécute l'action demandée en arguments. `down` vise toujours un seul module.
pub async fn run(migrators: &[Migrator]) -> ExitCode {
    let arguments: Vec<_> = env::args().skip(1).collect();
    match execute(migrators, &arguments).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("Erreur : {error}");
            ExitCode::FAILURE
        }
    }
}

async fn execute(migrators: &[Migrator], arguments: &[String]) -> Result<(), Failure> {
    let arguments: Vec<_> = arguments.iter().map(String::as_str).collect();
    match arguments.as_slice() {
        ["up"] => for_each(migrators, None, Action::Up).await,
        ["up", module] => for_each(migrators, Some(module), Action::Up).await,
        ["status"] => for_each(migrators, None, Action::Status).await,
        ["status", module] => for_each(migrators, Some(module), Action::Status).await,
        ["down", module, steps] => {
            let steps = steps.parse().map_err(|_| Failure::Usage)?;
            for_each(migrators, Some(module), Action::Down(steps)).await
        }
        _ => Err(Failure::Usage),
    }
}

#[derive(Clone, Copy)]
enum Action {
    Up,
    Status,
    Down(u32),
}

async fn for_each(
    migrators: &[Migrator],
    module: Option<&str>,
    action: Action,
) -> Result<(), Failure> {
    let selected = migrators
        .iter()
        .filter(|m| module.is_none_or(|name| m.module == name));
    let selected: Vec<_> = selected.collect();
    if let (Some(module), true) = (module, selected.is_empty()) {
        return Err(Failure::UnknownModule(module.to_owned()));
    }
    for migrator in selected {
        let database = connect(&migrator.module, migrator.kind).await?;
        let failed = |source| Failure::Migration {
            module: migrator.module.clone(),
            source,
        };
        match action {
            Action::Up => {
                let count = migrator.apply(&database).await.map_err(failed)?;
                println!("{} : {count} migration(s) appliquée(s)", migrator.module);
            }
            Action::Down(steps) => migrator.revert(&database, steps).await.map_err(failed)?,
            Action::Status => {}
        }
        if !matches!(action, Action::Up) {
            print_status(migrator, &database).await.map_err(failed)?;
        }
    }
    Ok(())
}

async fn print_status(
    migrator: &Migrator,
    database: &sea_orm::DatabaseConnection,
) -> Result<(), DbErr> {
    println!("{}", migrator.module);
    for status in migrator.status(database).await? {
        let state = if status.applied {
            "appliquée"
        } else {
            "en attente"
        };
        println!("  {state:<11} {}", status.name);
    }
    Ok(())
}
