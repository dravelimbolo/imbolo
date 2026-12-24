//! Commande `fw evolve`.

use std::process::ExitCode;

use anyhow::bail;
use clap::{ArgGroup, Args, Subcommand, ValueEnum};
use imbolo_evolve::{Plan, Request};
use imbolo_manifest::TransactionStrategy;

use crate::project::Project;

#[derive(Debug, Args)]
#[command(args_conflicts_with_subcommands = true, arg_required_else_help = true)]
pub struct Arguments {
    #[command(subcommand)]
    action: Option<Action>,
    #[command(flatten)]
    change: Option<Change>,
}

#[derive(Debug, Subcommand)]
enum Action {
    /// Annule la dernière évolution par un nouveau commit
    Rollback,
}

#[derive(Debug, Args)]
#[command(group = ArgGroup::new("mode").required(true).args(["plan", "apply"]))]
struct Change {
    /// Architecture visée
    #[arg(long, value_enum)]
    to: Target,
    /// Module à extraire, ou à replacer dans l'application
    #[arg(long, value_name = "NOM", required_if_eq("to", "microservices"))]
    module: Option<String>,
    /// Affiche les effets sans rien écrire
    #[arg(long)]
    plan: bool,
    /// Transforme sur une branche dédiée, si les mêmes tests passent avant et après
    #[arg(long)]
    apply: bool,
    /// Stratégie d'une transaction coupée, par exemple passer_commande=saga
    #[arg(long = "decision", value_name = "TRANSACTION=STRATÉGIE", value_parser = decision)]
    decisions: Vec<(String, TransactionStrategy)>,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum Target {
    /// Sépare les contrats d'un monolithe, ou replace un service avec --module
    MonolitheModulaire,
    /// Permet aux modules de s'écouter
    Evenementiel,
    /// Passe l'organisation du code du N-tiers à l'hexagonal
    Hexagonal,
    /// Extrait le module dans un service séparé
    Microservices,
}

fn decision(text: &str) -> Result<(String, TransactionStrategy), String> {
    match text.split_once('=') {
        Some((name, "saga")) => Ok((name.to_owned(), TransactionStrategy::Saga)),
        Some((_, "outbox")) => Err("l'outbox change la réponse donnée à l'utilisateur : remplacer begin_shared par un événement, voir docs/evenements.md".into()),
        Some((_, "idempotence")) => {
            Err("l'idempotence seule ne défait pas une étape réussie, choisir saga".into())
        }
        _ => Err("forme attendue : nom_de_transaction=saga".into()),
    }
}

pub fn run(project: &Project, arguments: Arguments) -> anyhow::Result<ExitCode> {
    match (arguments.action, arguments.change) {
        (Some(Action::Rollback), _) => rollback(project)?,
        (None, Some(change)) => evolve(project, change)?,
        (None, None) => bail!("préciser --plan, --apply ou rollback"),
    }
    Ok(ExitCode::SUCCESS)
}

fn evolve(project: &Project, change: Change) -> anyhow::Result<()> {
    let request = match (change.to, change.module) {
        (Target::Microservices, Some(module)) => Request::Extract {
            module,
            decisions: change.decisions.into_iter().collect(),
        },
        (Target::MonolitheModulaire, None) if change.decisions.is_empty() => Request::Modularize,
        (Target::MonolitheModulaire, Some(module)) if change.decisions.is_empty() => {
            Request::Regroup { module }
        }
        (Target::Evenementiel, None) if change.decisions.is_empty() => Request::EventDriven,
        (Target::Hexagonal, None) if change.decisions.is_empty() => Request::Hexagonal,
        (Target::MonolitheModulaire | Target::Evenementiel | Target::Hexagonal, _) => {
            bail!(
                "cette évolution n'accepte pas --decision, et --module ne sert qu'à microservices et monolithe-modulaire"
            )
        }
        (Target::Microservices, None) => bail!("préciser --module"),
    };
    if !change.apply {
        let plan = Plan::compute(&project.root, &project.manifest, &request)?;
        print!("{plan}\nSimulation terminée, aucun fichier modifié.\n");
        return Ok(());
    }
    let applied = imbolo_evolve::apply(&project.root, &project.manifest, &request, &mut step)?;
    println!("\nÉvolution vérifiée sur la branche {}", applied.branch);
    println!("Relire   : git diff HEAD...{}", applied.branch);
    println!("Adopter  : git merge --ff-only {}", applied.branch);
    println!("Renoncer : git branch -D {}", applied.branch);
    Ok(())
}

fn rollback(project: &Project) -> anyhow::Result<()> {
    let result = imbolo_evolve::rollback(&project.root, &mut step)?;
    println!(
        "\nÉvolution {} annulée par {}",
        short(&result.evolution),
        short(&result.commit)
    );
    println!("Le travail ajouté depuis est conservé.");
    println!(
        "Les données ne sont pas concernées : celles écrites par un service extrait restent à reprendre."
    );
    Ok(())
}

fn step(message: &str) {
    println!("{message}...");
}

fn short(commit: &str) -> &str {
    commit.get(..8).unwrap_or(commit)
}
