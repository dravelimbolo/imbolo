//! Choix de l'architecture d'un nouveau projet.

use anyhow::{Context, bail};
use clap::builder::PossibleValue;
use clap::{Args, ValueEnum};
use imbolo_manifest::{CodeStyle, Deployment};
use inquire::Select;

use crate::guide;
use crate::recommendation::{Complexity, Load, Profile, Recommendation, Team, recommend};

#[derive(Debug, Args)]
pub struct Preferences {
    /// Taille de l'équipe [défaut : petite]
    #[arg(long, value_enum)]
    equipe: Option<Team>,
    /// Richesse des règles métier [défaut : moyenne]
    #[arg(long, value_enum)]
    complexite: Option<Complexity>,
    /// Trafic attendu [défaut : moderee]
    #[arg(long, value_enum)]
    charge: Option<Load>,
    /// Organisation du code [défaut : celle recommandée]
    #[arg(long, value_enum)]
    code: Option<Choice<CodeStyle>>,
    /// Déploiement [défaut : celui recommandé]
    #[arg(long, value_enum)]
    deploiement: Option<Choice<Deployment>>,
}

/// Valeur du manifeste acceptée sur la ligne de commande.
#[derive(Debug, Clone, Copy)]
struct Choice<T>(T);

impl ValueEnum for Choice<CodeStyle> {
    fn value_variants<'a>() -> &'a [Self] {
        &[Self(CodeStyle::NTiers), Self(CodeStyle::Hexagonal)]
    }

    fn to_possible_value(&self) -> Option<PossibleValue> {
        Some(described(self.0.as_str()))
    }
}

impl ValueEnum for Choice<Deployment> {
    fn value_variants<'a>() -> &'a [Self] {
        &[
            Self(Deployment::Monolith),
            Self(Deployment::ModularMonolith),
            Self(Deployment::EventDriven),
            Self(Deployment::Microservices),
        ]
    }

    fn to_possible_value(&self) -> Option<PossibleValue> {
        Some(described(self.0.as_str()))
    }
}

pub(super) fn described(name: &'static str) -> PossibleValue {
    let suited = guide::find(name).map_or("", |guide| guide.suited);
    PossibleValue::new(name).help(suited)
}

impl Preferences {
    /// Recommande, puis applique les choix du développeur. Les deux modes suivent les mêmes règles.
    pub fn choose(self, interactive: bool) -> anyhow::Result<(CodeStyle, Deployment)> {
        let is_decided = self.code.is_some() && self.deploiement.is_some();
        let asks = interactive && !is_decided;
        let profile = Profile {
            team: answer(self.equipe, asks, "Taille de l'équipe", Team::Petite)?,
            complexity: answer(
                self.complexite,
                asks,
                "Complexité métier",
                Complexity::Moyenne,
            )?,
            load: answer(self.charge, asks, "Charge attendue", Load::Moderee)?,
        };
        let recommendation = recommend(profile);
        if !is_decided {
            present(&recommendation);
        }
        let code = match self.code {
            Some(Choice(code)) => code,
            None if asks => select("Organisation du code", &CodeStyle::ALL, recommendation.code)?,
            None => recommendation.code,
        };
        let deployment = match self.deploiement {
            Some(Choice(deployment)) => deployment,
            None if asks => select("Déploiement", &AVAILABLE, recommendation.deployment)?,
            None => recommendation.deployment,
        };
        ensure_available(deployment)?;
        Ok((code, deployment))
    }
}

/// Déploiements possibles dès la création.
const AVAILABLE: [Deployment; 3] = [
    Deployment::Monolith,
    Deployment::ModularMonolith,
    Deployment::EventDriven,
];

fn ensure_available(deployment: Deployment) -> anyhow::Result<()> {
    if AVAILABLE.contains(&deployment) {
        return Ok(());
    }
    let name = deployment.as_str();
    let notice = guide::find(name).and_then(|guide| guide.notice);
    bail!(
        "un projet ne peut pas commencer en {name}. {}\nCommencer avec : --deploiement monolithe-modulaire",
        notice.unwrap_or_default()
    )
}

fn present(recommendation: &Recommendation) {
    let (code, deployment) = (
        recommendation.code.as_str(),
        recommendation.deployment.as_str(),
    );
    println!("\nRecommandé : {deployment} + {code}");
    for reason in &recommendation.reasons {
        println!("  {reason}");
    }
    let guides = [deployment, code].into_iter().filter_map(guide::find);
    for guide in guides {
        println!("  {} évolue vers : {}", guide.name, guide.evolutions);
    }
    println!("  Détail : fw explain {code}\n");
}

/// Réponse donnée en option, demandée, ou valeur habituelle.
fn answer<T: ValueEnum + Copy>(
    given: Option<T>,
    asks: bool,
    question: &str,
    usual: T,
) -> anyhow::Result<T> {
    match given {
        Some(value) => Ok(value),
        None if !asks => Ok(usual),
        None => {
            let label = |value: &T| {
                let value = value.to_possible_value().unwrap_or_default();
                let help = value.get_help().map(ToString::to_string);
                help.unwrap_or_else(|| value.get_name().to_owned())
            };
            let values = T::value_variants();
            let usual = usual.to_possible_value();
            let start = values.iter().position(|v| v.to_possible_value() == usual);
            pick(question, values.iter().map(label).collect(), start).map(|index| values[index])
        }
    }
}

trait Named: Copy + PartialEq {
    fn name(self) -> &'static str;
}

impl Named for CodeStyle {
    fn name(self) -> &'static str {
        self.as_str()
    }
}

impl Named for Deployment {
    fn name(self) -> &'static str {
        self.as_str()
    }
}

fn select<T: Named>(question: &str, values: &[T], recommended: T) -> anyhow::Result<T> {
    let label = |value: &T| {
        let suited = guide::find(value.name()).map_or("", |guide| guide.suited);
        format!("{} : {suited}", value.name())
    };
    let start = values.iter().position(|value| *value == recommended);
    pick(question, values.iter().map(label).collect(), start).map(|index| values[index])
}

pub(super) fn pick(
    question: &str,
    labels: Vec<String>,
    start: Option<usize>,
) -> anyhow::Result<usize> {
    let question = Select::new(question, labels)
        .with_starting_cursor(start.unwrap_or_default())
        .with_help_message("Flèches pour choisir, Entrée pour valider");
    Ok(question.raw_prompt().context("création abandonnée")?.index)
}
