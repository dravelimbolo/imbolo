//! Choix de l'interface d'un nouveau projet.

use clap::ValueEnum;
use clap::builder::PossibleValue;
use imbolo_manifest::InterfaceKind;

use super::architecture::{described, pick};
use crate::guide;

const NONE: &str = "aucun";
const CHOICES: [Choice; 5] = [
    Choice(Some(InterfaceKind::Server)),
    Choice(Some(InterfaceKind::React)),
    Choice(Some(InterfaceKind::Vue)),
    Choice(Some(InterfaceKind::Angular)),
    Choice(None),
];

/// Interface acceptée sur la ligne de commande.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Choice(pub Option<InterfaceKind>);

impl Choice {
    fn name(self) -> &'static str {
        self.0.map_or(NONE, InterfaceKind::as_str)
    }
}

impl ValueEnum for Choice {
    fn value_variants<'a>() -> &'a [Self] {
        &CHOICES
    }

    fn to_possible_value(&self) -> Option<PossibleValue> {
        Some(described(self.name()))
    }
}

/// Demande l'interface, avec l'usage auquel chacune convient.
pub fn ask() -> anyhow::Result<Choice> {
    let label = |choice: Choice| {
        let suited = guide::find(choice.name()).map_or("", |guide| guide.suited);
        format!("{} : {suited}", choice.name())
    };
    let labels = CHOICES.map(label).to_vec();
    pick("Interface", labels, None).map(|index| CHOICES[index])
}
