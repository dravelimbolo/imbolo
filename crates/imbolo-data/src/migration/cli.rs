//! Programme de migration, compilé dans chaque projet et piloté par `fw migrate`.

use std::env;
use std::process::ExitCode;

use sea_orm::{DatabaseConnection, DbErr};

use super::{Migrator, Source, Status};
use crate::{DataError, connect};

/// Échec d'une migration, avec le module concerné.
#[derive(Debug, thiserror::Error)]
enum Failure {
    #[error("usage : migrate <up|status|down|demo> [module] [étapes]")]
    Usage,
    #[error("le module « {0} » n'a pas de migration")]
    UnknownModule(String),
    #[error("aucun exemple à ajouter : lancer d'abord fw generate demo <module>")]
    NoDemo,
    #[error("{0} : des migrations sont en attente, lancer d'abord fw migrate")]
    Pending(String),
    #[error("{module} : {source}. Les exemples déjà ajoutés restent dans la base")]
    Demo {
        module: String,
        source: imbolo_runtime::Error,
    },
    #[error("{0}")]
    Command(imbolo_runtime::Error),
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
        ["demo"] => demo(migrators, None).await,
        ["demo", module] => demo(migrators, Some(module)).await,
        ["down", module, steps] => {
            let steps = steps.parse().map_err(|_| Failure::Usage)?;
            for_each(migrators, Some(module), Action::Down(steps)).await
        }
        [name, arguments @ ..] => command(migrators, name, arguments).await,
        [] => Err(Failure::Usage),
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
    for migrator in select(migrators, module)? {
        let store = Store::open(migrator).await?;
        store
            .act(migrator, action)
            .await
            .map_err(|source| Failure::Migration {
                module: migrator.module.clone(),
                source,
            })?;
    }
    Ok(())
}

/// Base ouverte, en SQL ou en documents.
enum Store {
    Tables(DatabaseConnection),
    #[cfg(feature = "mongodb")]
    Documents(crate::mongo::Database, crate::mongo::Migrations),
}

impl Store {
    async fn open(migrator: &Migrator) -> Result<Self, DataError> {
        let module = &migrator.module;
        Ok(match migrator.source {
            Source::Tables(kind, _) => Self::Tables(connect(module, kind).await?),
            #[cfg(feature = "mongodb")]
            Source::Documents(migrations) => {
                Self::Documents(crate::mongo::connect(module).await?, migrations())
            }
        })
    }

    async fn act(&self, migrator: &Migrator, action: Action) -> Result<(), DbErr> {
        let module = &migrator.module;
        match action {
            Action::Up => {
                let count = match self {
                    Self::Tables(database) => migrator.apply(database).await?,
                    #[cfg(feature = "mongodb")]
                    Self::Documents(database, list) => {
                        crate::mongo::apply(database, module, list).await?
                    }
                };
                println!("{module} : {count} migration(s) appliquée(s)");
                return Ok(());
            }
            Action::Down(steps) => match self {
                Self::Tables(database) => migrator.revert(database, steps).await?,
                #[cfg(feature = "mongodb")]
                Self::Documents(database, list) => {
                    crate::mongo::revert(database, module, list, steps).await?;
                }
            },
            Action::Status => {}
        }
        let status = match self {
            Self::Tables(database) => migrator.status(database).await?,
            #[cfg(feature = "mongodb")]
            Self::Documents(database, list) => crate::mongo::status(database, module, list).await?,
        };
        print_status(module, &status);
        Ok(())
    }
}

fn select<'a>(
    migrators: &'a [Migrator],
    module: Option<&str>,
) -> Result<Vec<&'a Migrator>, Failure> {
    let selected = migrators
        .iter()
        .filter(|m| module.is_none_or(|name| m.module == name));
    let selected: Vec<_> = selected.collect();
    match module {
        Some(module) if selected.is_empty() => Err(Failure::UnknownModule(module.to_owned())),
        _ => Ok(selected),
    }
}

/// Ajoute les exemples des modules qui en ont.
async fn demo(migrators: &[Migrator], module: Option<&str>) -> Result<(), Failure> {
    let mut selected = select(migrators, module)?;
    selected.retain(|migrator| migrator.demo.is_some());
    if selected.is_empty() {
        return Err(Failure::NoDemo);
    }
    for migrator in selected {
        let Some(create) = migrator.demo else {
            continue;
        };
        let module = &migrator.module;
        let database = connect(module, migrator.kind()?).await?;
        ensure_ready(migrator, &database).await?;
        let created = create(database).await.map_err(|source| Failure::Demo {
            module: module.clone(),
            source: explained(source),
        })?;
        if created {
            println!("{module} : exemples ajoutés");
        } else {
            println!("{module} : contient déjà des données, rien n'a été ajouté");
        }
    }
    Ok(())
}

/// Refuse une écriture dans une base dont les tables ne sont pas à jour.
async fn ensure_ready(migrator: &Migrator, database: &DatabaseConnection) -> Result<(), Failure> {
    let module = &migrator.module;
    let status = migrator.status(database).await;
    let status = status.map_err(|source| Failure::Migration {
        module: module.clone(),
        source,
    })?;
    if status.iter().any(|migration| !migration.applied) {
        return Err(Failure::Pending(module.clone()));
    }
    Ok(())
}

/// Lance la commande d'un module, comme `superuser`.
async fn command(migrators: &[Migrator], name: &str, arguments: &[&str]) -> Result<(), Failure> {
    let mut commands = migrators
        .iter()
        .filter_map(|migrator| migrator.command.map(|command| (migrator, command)));
    let found = commands.find(|(_, command)| command.name == name);
    let (migrator, command) = found.ok_or(Failure::Usage)?;
    let database = connect(&migrator.module, migrator.kind()?).await?;
    ensure_ready(migrator, &database).await?;
    let arguments = arguments.iter().map(|text| (*text).to_owned()).collect();
    let answer = (command.run)(database, arguments).await;
    println!(
        "{}",
        answer.map_err(|error| Failure::Command(explained(error)))?
    );
    Ok(())
}

/// Ajoute au message l'explication de chaque champ refusé.
fn explained(mut error: imbolo_runtime::Error) -> imbolo_runtime::Error {
    for (name, message) in &error.fields {
        error.message += &format!(", {name} {message}");
    }
    error
}

fn print_status(module: &str, list: &[Status]) {
    println!("{module}");
    for status in list {
        let state = if status.applied {
            "appliquée"
        } else {
            "en attente"
        };
        println!("  {state:<11} {}", status.name);
    }
}
