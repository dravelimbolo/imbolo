//! Recommandation d'une architecture selon la situation du projet.

use clap::ValueEnum;
use imbolo_manifest::{CodeStyle, Deployment};

/// Taille de l'équipe.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum Team {
    /// Une personne
    Seul,
    /// 2 à 5 personnes
    Petite,
    /// 6 personnes ou plus
    Grande,
}

/// Richesse des règles métier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum Complexity {
    /// Surtout enregistrer et afficher
    Simple,
    /// Quelques règles et calculs
    Moyenne,
    /// Beaucoup de règles qui changent
    Riche,
}

/// Trafic attendu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum Load {
    /// Usage interne ou essai
    Faible,
    /// Site ou application courante
    Moderee,
    /// Trafic important ou très inégal
    Forte,
}

/// Situation du projet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Profile {
    pub team: Team,
    pub complexity: Complexity,
    pub load: Load,
}

/// Choix proposé, avec ses raisons.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recommendation {
    pub code: CodeStyle,
    pub deployment: Deployment,
    pub reasons: Vec<&'static str>,
}

/// Recommande une architecture. Le développeur reste libre d'en choisir une autre.
pub fn recommend(profile: Profile) -> Recommendation {
    let mut reasons = Vec::new();
    let code = if profile.complexity == Complexity::Simple {
        reasons.push("Métier simple : le N-tiers suffit et demande moins de fichiers");
        CodeStyle::NTiers
    } else {
        reasons.push("Des règles métier à protéger : l'hexagonal les isole de la technique");
        CodeStyle::Hexagonal
    };
    let is_small = profile.team == Team::Seul
        && profile.complexity == Complexity::Simple
        && profile.load != Load::Forte;
    let deployment = if is_small {
        reasons.push("Une seule personne : un monolithe se démarre et se déploie sans effort");
        Deployment::Monolith
    } else {
        reasons.push("Un seul déploiement, avec des modules prêts à être séparés");
        Deployment::ModularMonolith
    };
    if profile.team == Team::Grande || profile.load == Load::Forte {
        reasons.push(
            "Équipe grande ou charge forte : extraire un module en service quand le besoin est mesuré",
        );
    }
    Recommendation {
        code,
        deployment,
        reasons,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn choice(team: Team, complexity: Complexity, load: Load) -> (CodeStyle, Deployment) {
        let found = recommend(Profile {
            team,
            complexity,
            load,
        });
        assert!(!found.reasons.is_empty());
        (found.code, found.deployment)
    }

    #[test]
    fn recommande_selon_la_situation() {
        let modular = Deployment::ModularMonolith;
        for (team, complexity, load, expected) in [
            (
                Team::Seul,
                Complexity::Simple,
                Load::Faible,
                (CodeStyle::NTiers, Deployment::Monolith),
            ),
            (
                Team::Seul,
                Complexity::Simple,
                Load::Forte,
                (CodeStyle::NTiers, modular),
            ),
            (
                Team::Petite,
                Complexity::Simple,
                Load::Faible,
                (CodeStyle::NTiers, modular),
            ),
            (
                Team::Seul,
                Complexity::Riche,
                Load::Faible,
                (CodeStyle::Hexagonal, modular),
            ),
            (
                Team::Petite,
                Complexity::Moyenne,
                Load::Moderee,
                (CodeStyle::Hexagonal, modular),
            ),
            (
                Team::Grande,
                Complexity::Riche,
                Load::Forte,
                (CodeStyle::Hexagonal, modular),
            ),
        ] {
            assert_eq!(choice(team, complexity, load), expected);
        }
    }
}
