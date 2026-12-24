//! Explication des architectures.

/// Présentation d'une architecture.
pub struct Guide {
    /// Nom employé dans `fw.toml` et sur la ligne de commande.
    pub name: &'static str,
    pub axis: Axis,
    pub summary: &'static str,
    pub suited: &'static str,
    pub advantages: &'static [&'static str],
    pub constraints: &'static [&'static str],
    pub evolutions: &'static str,
    /// Ce que l'outil ne sait pas encore faire.
    pub notice: Option<&'static str>,
}

/// Les choix indépendants d'un projet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Axis {
    Code,
    Deployment,
    Interface,
}

impl Axis {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Code => "Organisation du code",
            Self::Deployment => "Déploiement",
            Self::Interface => "Interface",
        }
    }
}

pub const GUIDES: [Guide; 11] = [
    Guide {
        name: "n-tiers",
        axis: Axis::Code,
        summary: "Des couches successives : contrôleurs, services, repositories, modèles.",
        suited: "Prototype, CRUD, petite équipe",
        advantages: &[
            "Peu de fichiers à comprendre",
            "Organisation connue de tous",
        ],
        constraints: &[
            "Les services dépendent de la couche de stockage",
            "Le couplage grandit avec le métier",
        ],
        evolutions: "hexagonal",
        notice: Some("Le passage automatique vers hexagonal n'est pas encore disponible"),
    },
    Guide {
        name: "hexagonal",
        axis: Axis::Code,
        summary: "Le métier au centre. Il déclare ses besoins, les adaptateurs y répondent.",
        suited: "Métier riche, tests exigeants",
        advantages: &[
            "Le métier ne connaît ni la base ni le web",
            "Remplacer une technique ne touche pas aux cas d'usage",
        ],
        constraints: &["Plus de dossiers et d'abstractions qu'en N-tiers"],
        evolutions: "tous les déploiements",
        notice: None,
    },
    Guide {
        name: "monolithe",
        axis: Axis::Deployment,
        summary: "Un seul programme, sans frontière stricte entre les modules.",
        suited: "Prototype, une seule personne",
        advantages: &["Un seul déploiement", "Le plus simple à démarrer"],
        constraints: &["Les modules se mélangent vite sans discipline"],
        evolutions: "monolithe-modulaire",
        notice: None,
    },
    Guide {
        name: "monolithe-modulaire",
        axis: Axis::Deployment,
        summary: "Un seul programme, des modules isolés qui s'appellent par contrat.",
        suited: "Produit qui va durer",
        advantages: &[
            "Un seul déploiement",
            "Chaque module peut devenir un service plus tard",
        ],
        constraints: &["Un contrat à écrire pour chaque module appelé par un autre"],
        evolutions: "microservices, evenementiel",
        notice: None,
    },
    Guide {
        name: "evenementiel",
        axis: Axis::Deployment,
        summary: "Les modules réagissent à des événements au lieu de s'appeler.",
        suited: "Traitements asynchrones, découplage",
        advantages: &[
            "Un module en panne ne bloque pas les autres",
            "Ajouter une réaction ne modifie pas l'émetteur",
        ],
        constraints: &[
            "Les données deviennent cohérentes après un délai",
            "Le débogage suit plusieurs traitements",
        ],
        evolutions: "microservices",
        notice: Some("Un module en écoute un autre avec « ecoute » dans fw.toml"),
    },
    Guide {
        name: "microservices",
        axis: Axis::Deployment,
        summary: "Des modules déployés séparément, reliés par le réseau.",
        suited: "Plusieurs équipes, charges inégales",
        advantages: &[
            "Chaque service se déploie et se dimensionne seul",
            "Une panne reste limitée à un service",
        ],
        constraints: &[
            "Un appel peut échouer ou être lent",
            "Une transaction ne couvre plus deux services",
            "L'exploitation demande plus de travail",
        ],
        evolutions: "regroupement en monolithe-modulaire",
        notice: Some(
            "S'obtient à partir d'un projet existant : fw evolve --module <nom> --to microservices",
        ),
    },
    Guide {
        name: "serveur",
        axis: Axis::Interface,
        summary: "Le serveur rend des pages HTML, avec des composants et des styles fournis.",
        suited: "Gestion, formulaires, équipe Rust sans client séparé",
        advantages: &[
            "Aucun JavaScript à écrire ni à construire",
            "Un gabarit incorrect est refusé à la compilation",
            "Les écrans suivent leur module quand il devient un service",
        ],
        constraints: &["Chaque action recharge la page"],
        evolutions: "react, vue ou angular s'ajoute à côté avec fw add",
        notice: Some("Les gabarits utilisent la syntaxe Jinja, avec Askama"),
    },
    Guide {
        name: "react",
        axis: Axis::Interface,
        summary: "Un client React séparé, relié à l'API par des types produits depuis OpenAPI.",
        suited: "Équipe React, écrans riches ou mis à jour en direct",
        advantages: &[
            "Les outils habituels : Vite, React Router, TanStack Query, Vitest",
            "Un changement de l'API est signalé à la compilation du client",
            "Même origine que l'API : aucun jeton à ranger dans le navigateur",
        ],
        constraints: &[
            "Node 22 ou plus récent est nécessaire pour construire le client",
            "Le client se met à jour avec fw generate client quand l'API change",
        ],
        evolutions: "s'ajoute à un projet existant avec fw add react",
        notice: Some("Avec serveur, les deux interfaces coexistent : le client est sous /app/"),
    },
    Guide {
        name: "vue",
        axis: Axis::Interface,
        summary: "Un client Vue séparé, relié à l'API par des types produits depuis OpenAPI.",
        suited: "Équipe Vue, écrans riches ou mis à jour en direct",
        advantages: &[
            "Les outils habituels : Vite, Vue Router, TanStack Query, Vitest",
            "Un changement de l'API est signalé à la compilation du client",
            "Même origine que l'API : aucun jeton à ranger dans le navigateur",
        ],
        constraints: &[
            "Node 22 ou plus récent est nécessaire pour construire le client",
            "Le client se met à jour avec fw generate client quand l'API change",
        ],
        evolutions: "s'ajoute à un projet existant avec fw add vue",
        notice: Some("Avec serveur, les deux interfaces coexistent : le client est sous /app/"),
    },
    Guide {
        name: "angular",
        axis: Axis::Interface,
        summary: "Un client Angular séparé, relié à l'API par des types produits depuis OpenAPI.",
        suited: "Équipe Angular, écrans riches ou mis à jour en direct",
        advantages: &[
            "Les outils habituels : Angular CLI, signaux, TanStack Query, Vitest",
            "Un changement de l'API est signalé à la compilation du client",
            "Même origine que l'API : aucun jeton à ranger dans le navigateur",
        ],
        constraints: &[
            "Node 22 ou plus récent est nécessaire pour construire le client",
            "Le client se met à jour avec fw generate client quand l'API change",
        ],
        evolutions: "s'ajoute à un projet existant avec fw add angular",
        notice: Some("Avec serveur, les deux interfaces coexistent : le client est sous /app/"),
    },
    Guide {
        name: "aucun",
        axis: Axis::Interface,
        summary: "Le projet fournit seulement des API et leur documentation.",
        suited: "Application mobile, client existant, services",
        advantages: &["Rien à maintenir en dehors de l'API"],
        constraints: &["Les écrans restent à créer et à relier"],
        evolutions: "react, vue ou angular, avec fw add ; serveur, à la main",
        notice: None,
    },
];

/// Retrouve une architecture par son nom.
pub fn find(name: &str) -> Option<&'static Guide> {
    GUIDES.iter().find(|guide| guide.name == name)
}

#[cfg(test)]
mod tests {
    use imbolo_manifest::{CodeStyle, Deployment, InterfaceKind};

    use super::*;

    #[test]
    fn explique_chaque_valeur_du_manifeste() {
        let codes = CodeStyle::ALL.map(CodeStyle::as_str);
        let deployments = Deployment::ALL.map(Deployment::as_str);
        let interfaces = InterfaceKind::ALL.map(InterfaceKind::as_str);
        let names = codes.into_iter().chain(deployments).chain(interfaces);
        let names: Vec<_> = names.chain(["aucun"]).collect();
        assert_eq!(names, GUIDES.map(|guide| guide.name));
    }
}
