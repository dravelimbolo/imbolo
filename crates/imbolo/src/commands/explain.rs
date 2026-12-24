//! Commande `fw explain`.

use std::process::ExitCode;

use clap::Args;
use clap::builder::PossibleValuesParser;

use crate::guide::{self, Axis, GUIDES, Guide};

#[derive(Debug, Args)]
pub struct Arguments {
    /// Architecture ou interface à expliquer. Sans nom, toutes sont comparées
    #[arg(value_parser = PossibleValuesParser::new(GUIDES.map(|guide| guide.name)))]
    architecture: Option<String>,
}

pub fn run(arguments: &Arguments) -> ExitCode {
    match arguments.architecture.as_deref().and_then(guide::find) {
        Some(guide) => describe(guide),
        None => compare(),
    }
    ExitCode::SUCCESS
}

fn describe(guide: &Guide) {
    println!("{}\n{}\n", guide.name, guide.summary);
    println!("Choix         {}", guide.axis.label());
    println!("Adapté à      {}", guide.suited);
    list("Avantages", guide.advantages);
    list("Contraintes", guide.constraints);
    println!("Évolutions    {}", guide.evolutions);
    if let Some(notice) = guide.notice {
        println!("\nÀ savoir : {notice}");
    }
}

fn list(title: &str, items: &[&str]) {
    for (index, item) in items.iter().enumerate() {
        println!("{:<14}{item}", if index == 0 { title } else { "" });
    }
}

fn compare() {
    println!("Un projet combine une organisation du code, un déploiement et une interface.");
    for axis in [Axis::Code, Axis::Deployment, Axis::Interface] {
        println!("\n{}", axis.label());
        for guide in GUIDES.iter().filter(|guide| guide.axis == axis) {
            println!("  {:<21}{}", guide.name, guide.suited);
        }
    }
    println!("\nDétail : fw explain <nom>");
}
