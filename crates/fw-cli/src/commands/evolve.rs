//! Commande `fw evolve`.

use std::process::ExitCode;

use clap::{Args, ValueEnum};
use fw_evolve::{Plan, Request};
use fw_manifest::TransactionStrategy;

use crate::project::Project;

#[derive(Debug, Args)]
pub struct Arguments {
    /// Architecture visée
    #[arg(long, value_enum)]
    to: Target,
    /// Module à transformer
    #[arg(long, value_name = "NOM")]
    module: String,
    /// Affiche les effets sans rien écrire
    #[arg(long, required = true)]
    plan: bool,
    /// Stratégie d'une transaction coupée, par exemple passer_commande=saga
    #[arg(long = "decision", value_name = "TRANSACTION=STRATÉGIE", value_parser = decision)]
    decisions: Vec<(String, TransactionStrategy)>,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum Target {
    /// Extrait le module dans un service séparé
    Microservices,
}

fn decision(text: &str) -> Result<(String, TransactionStrategy), String> {
    match text.split_once('=') {
        Some((name, "saga")) => Ok((name.to_owned(), TransactionStrategy::Saga)),
        Some((_, "outbox")) => Err("outbox n'est pas encore disponible, prévu au jalon J5".into()),
        Some((_, "idempotence")) => {
            Err("l'idempotence seule ne défait pas une étape réussie, choisir saga".into())
        }
        _ => Err("forme attendue : nom_de_transaction=saga".into()),
    }
}

pub fn run(project: &Project, arguments: Arguments) -> anyhow::Result<ExitCode> {
    let Target::Microservices = arguments.to;
    let decisions = arguments.decisions.into_iter().collect();
    let request = Request {
        module: arguments.module,
        decisions,
    };
    let plan = Plan::compute(&project.root, &project.manifest, &request)?;
    print!("{plan}\nSimulation terminée, aucun fichier modifié.\n");
    Ok(ExitCode::SUCCESS)
}
