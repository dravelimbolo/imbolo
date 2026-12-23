//! Point d'entrée de la commande `fw`.

mod brand;

use clap::{CommandFactory, FromArgMatches, Parser};

/// Arguments de la ligne de commande.
#[derive(Debug, Parser)]
#[command(name = "fw", version, arg_required_else_help = true)]
struct Cli {}

fn main() {
    let about = format!(
        "{} : framework Rust multi-architecture",
        brand::FRAMEWORK_NAME
    );
    let matches = Cli::command().about(about).get_matches();
    if let Err(error) = Cli::from_arg_matches(&matches) {
        error.exit();
    }
}
