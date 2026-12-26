//! Commande `fw theme`.

use std::path::Path;
use std::process::ExitCode;

use anyhow::bail;
use clap::builder::PossibleValue;
use clap::{Args, ValueEnum};
use imbolo_manifest::Theme;

use super::architecture::pick;
use crate::project::Project;

const CHOICES: [Choice; 7] = [
    Choice(Theme::River),
    Choice(Theme::Neutral),
    Choice(Theme::Register),
    Choice(Theme::Pebble),
    Choice(Theme::Bootstrap),
    Choice(Theme::Material),
    Choice(Theme::Tailwind),
];

#[derive(Debug, Args)]
pub struct Arguments {
    /// Thème à appliquer [défaut : montre les thèmes et celui du projet]
    #[arg(value_enum)]
    name: Option<Choice>,
}

/// Thème accepté sur la ligne de commande.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Choice(pub Theme);

impl Choice {
    fn summary(self) -> &'static str {
        match self.0 {
            Theme::River => "charte d'Imbolo, sombre",
            Theme::Neutral => "gris et formes simples, à personnaliser",
            Theme::Register => {
                "grands textes et bandeau foncé, pour un service ou une administration"
            }
            Theme::Pebble => "pilules et coins arrondis, pour un service grand public",
            Theme::Bootstrap => "Bootstrap 5, pour une équipe qui le connaît déjà",
            Theme::Material => "MUI, Vuetify ou Angular Material selon le client",
            Theme::Tailwind => "classes de Tailwind CSS dans un client",
        }
    }
}

impl ValueEnum for Choice {
    fn value_variants<'a>() -> &'a [Self] {
        &CHOICES
    }

    fn to_possible_value(&self) -> Option<PossibleValue> {
        Some(PossibleValue::new(self.0.as_str()).help(self.summary()))
    }
}

/// Demande le thème d'un nouveau projet.
pub fn ask() -> anyhow::Result<Theme> {
    let label = |choice: Choice| format!("{} : {}", choice.0.as_str(), choice.summary());
    pick("Thème", CHOICES.map(label).to_vec(), None).map(|index| CHOICES[index].0)
}

pub fn run(project: &Project, arguments: &Arguments) -> anyhow::Result<ExitCode> {
    let current = project.manifest.interface().map(|found| found.theme);
    let Some(Choice(theme)) = arguments.name else {
        for choice in CHOICES {
            let mark = if current == Some(choice.0) { "*" } else { " " };
            println!("{mark} {:<10} {}", choice.0.as_str(), choice.summary());
        }
        return Ok(ExitCode::SUCCESS);
    };
    if current == Some(theme) {
        bail!("le projet emploie déjà le thème {}", theme.as_str());
    }
    let files = imbolo_scaffold::theme::change(&project.root, &project.manifest, theme)?;
    for file in &files {
        println!("{}", file.display());
    }
    println!("\nThème appliqué : {}", theme.as_str());
    let package = Path::new(imbolo_scaffold::theme::PACKAGE);
    if files.iter().any(|file| file == package) {
        println!("Paquets à installer : npm install --prefix client");
    }
    Ok(ExitCode::SUCCESS)
}
