//! Données décrites par le manifeste.

use std::collections::BTreeMap;

use serde::Deserialize;

use crate::SCHEMA_VERSION;

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Content {
    #[serde(default = "current_schema")]
    pub schema: u32,
    pub architecture: Architecture,
    #[serde(default)]
    pub defaults: Defaults,
    #[serde(default)]
    pub limits: Limits,
    pub interface: Option<Interface>,
    /// Langues proposées, celle par défaut en premier.
    #[serde(default, rename = "langues")]
    pub languages: Vec<String>,
    #[serde(default)]
    pub modules: BTreeMap<String, Module>,
}

/// Limites contrôlées par `fw check`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Limits {
    /// Lignes par fichier.
    #[serde(rename = "lignes_par_fichier")]
    pub lines_per_file: usize,
    /// Lignes par fonction.
    #[serde(rename = "lignes_par_fonction")]
    pub lines_per_function: usize,
    /// Complexité cyclomatique par fonction.
    #[serde(rename = "complexite")]
    pub complexity: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            lines_per_file: 400,
            lines_per_function: 60,
            complexity: 12,
        }
    }
}

/// Choix repris par les nouveaux modules.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Defaults {
    /// Base de données proposée.
    pub database: Option<Database>,
}

fn current_schema() -> u32 {
    SCHEMA_VERSION
}

/// Les deux axes d'architecture, indépendants l'un de l'autre.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Architecture {
    /// Organisation du code.
    pub code: CodeStyle,
    /// Déploiement et communication.
    #[serde(rename = "deploiement")]
    pub deployment: Deployment,
}

/// Écrans du projet. Sans cette section, il ne fournit que des API.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Interface {
    /// Façons de présenter les écrans, qui peuvent coexister.
    pub clients: Vec<InterfaceKind>,
    /// Apparence.
    #[serde(default)]
    pub theme: Theme,
    /// Syntaxe des pages du serveur.
    #[serde(default, rename = "gabarits")]
    pub syntax: TemplateSyntax,
    /// Fuseau des heures dans les pages du serveur, comme `Europe/Paris`.
    #[serde(rename = "fuseau")]
    pub zone: Option<String>,
}

/// Syntaxe des pages rendues par le serveur.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TemplateSyntax {
    /// Proche de Jinja et de Twig.
    #[default]
    Askama,
    /// Balises et directives de Vue, traduites pendant la compilation.
    Vue,
}

impl TemplateSyntax {
    /// Toutes les syntaxes.
    pub const ALL: [Self; 2] = [Self::Askama, Self::Vue];

    /// Nom employé dans le manifeste.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Askama => "askama",
            Self::Vue => "vue",
        }
    }
}

/// Façon de présenter les écrans.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum InterfaceKind {
    /// Pages HTML rendues par le serveur.
    #[serde(rename = "serveur")]
    Server,
    /// Client React, relié à l'API.
    React,
    /// Client Vue, relié à l'API.
    Vue,
    /// Client Angular, relié à l'API.
    Angular,
}

impl InterfaceKind {
    /// Toutes les interfaces.
    pub const ALL: [Self; 4] = [Self::Server, Self::React, Self::Vue, Self::Angular];

    /// Nom employé dans le manifeste.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Server => "serveur",
            Self::React => "react",
            Self::Vue => "vue",
            Self::Angular => "angular",
        }
    }

    /// Indique si les écrans forment un programme séparé, dans le dossier `client`.
    #[must_use]
    pub const fn is_client(self) -> bool {
        !matches!(self, Self::Server)
    }
}

/// Apparence des écrans.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
pub enum Theme {
    /// Charte d'Imbolo, sombre.
    #[default]
    #[serde(rename = "riviere")]
    River,
    /// Gris et formes simples, à personnaliser.
    #[serde(rename = "neutre")]
    Neutral,
    /// Grands textes, angles discrets et bandeau foncé.
    #[serde(rename = "registre")]
    Register,
    /// Pilules, coins très arrondis et page blanche.
    #[serde(rename = "galet")]
    Pebble,
    /// Bootstrap 5, sans son JavaScript.
    #[serde(rename = "bootstrap")]
    Bootstrap,
    /// Material Design 3, avec la bibliothèque de chaque client.
    #[serde(rename = "material")]
    Material,
    /// Tailwind CSS dans les clients.
    #[serde(rename = "tailwind")]
    Tailwind,
}

impl Theme {
    /// Tous les thèmes.
    pub const ALL: [Self; 7] = [
        Self::River,
        Self::Neutral,
        Self::Register,
        Self::Pebble,
        Self::Bootstrap,
        Self::Material,
        Self::Tailwind,
    ];

    /// Nom employé dans le manifeste.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::River => "riviere",
            Self::Neutral => "neutre",
            Self::Register => "registre",
            Self::Pebble => "galet",
            Self::Bootstrap => "bootstrap",
            Self::Material => "material",
            Self::Tailwind => "tailwind",
        }
    }
}

/// Organisation du code d'un module.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CodeStyle {
    /// Couches classiques.
    NTiers,
    /// Domaine isolé par des ports et des adaptateurs.
    Hexagonal,
}

/// Mode de déploiement du projet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum Deployment {
    /// Un seul bloc.
    #[serde(rename = "monolithe")]
    Monolith,
    /// Un seul processus, des modules isolés.
    #[serde(rename = "monolithe-modulaire")]
    ModularMonolith,
    /// Modules reliés par des événements.
    #[serde(rename = "evenementiel")]
    EventDriven,
    /// Services déployés séparément.
    #[serde(rename = "microservices")]
    Microservices,
}

/// Bases de données prises en charge.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Database {
    /// PostgreSQL.
    Postgres,
    /// MySQL.
    Mysql,
    /// SQLite.
    Sqlite,
    /// MongoDB, pour un module sans événement ni tâche.
    Mongodb,
}

impl Deployment {
    /// Tous les déploiements.
    pub const ALL: [Self; 4] = [
        Self::Monolith,
        Self::ModularMonolith,
        Self::EventDriven,
        Self::Microservices,
    ];

    /// Indique si les modules peuvent s'écouter.
    #[must_use]
    pub const fn allows_events(self) -> bool {
        matches!(self, Self::EventDriven | Self::Microservices)
    }

    /// Nom employé dans le manifeste.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Monolith => "monolithe",
            Self::ModularMonolith => "monolithe-modulaire",
            Self::EventDriven => "evenementiel",
            Self::Microservices => "microservices",
        }
    }

    /// Nom affiché aux personnes.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Monolith => "Monolithe",
            Self::ModularMonolith => "Monolithe modulaire",
            Self::EventDriven => "Événementiel",
            Self::Microservices => "Microservices",
        }
    }
}

impl Database {
    /// Bases SQL, les seules proposées à un projet entier.
    pub const RELATIONAL: [Self; 3] = [Self::Sqlite, Self::Postgres, Self::Mysql];

    /// Indique si la base parle SQL. Les comptes, les événements et les tâches le demandent.
    #[must_use]
    pub const fn is_relational(self) -> bool {
        !matches!(self, Self::Mongodb)
    }

    /// Nom employé dans le manifeste.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Postgres => "postgres",
            Self::Mysql => "mysql",
            Self::Sqlite => "sqlite",
            Self::Mongodb => "mongodb",
        }
    }

    /// Nom affiché aux personnes.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Postgres => "PostgreSQL",
            Self::Mysql => "MySQL",
            Self::Sqlite => "SQLite",
            Self::Mongodb => "MongoDB",
        }
    }
}

/// Lieu d'exécution d'un module.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Execution {
    /// Dans le processus de l'application.
    #[default]
    Local,
    /// Dans un service séparé.
    Service,
}

impl Execution {
    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::Local => "local",
            Self::Service => "service",
        }
    }
}

/// Description d'un module.
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Module {
    /// Base de données du module, s'il en utilise une.
    pub database: Option<Database>,
    /// Modules dont il utilise les contrats.
    #[serde(default, rename = "depend_de")]
    pub depends_on: Vec<String>,
    /// Modules dont il reçoit les événements.
    #[serde(default, rename = "ecoute")]
    pub listens_to: Vec<String>,
    /// Ressources créées par l'outil, dans leur ordre d'ajout.
    #[serde(default)]
    pub resources: Vec<String>,
    /// Lieu d'exécution.
    #[serde(default)]
    pub execution: Execution,
    /// Décisions prises pour les transactions qui traversent des services.
    #[serde(default)]
    pub transactions: BTreeMap<String, TransactionStrategy>,
}

/// Remplacement d'une transaction que plusieurs services se partagent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TransactionStrategy {
    /// Étapes idempotentes, annulées par compensation.
    Saga,
}

impl TransactionStrategy {
    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::Saga => "saga",
        }
    }
}

/// Dossiers d'un module, un par rôle. Chaque organisation a les siens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Layout {
    /// Règles métier.
    pub model: &'static str,
    /// Cas d'usage.
    pub service: &'static str,
    /// Stockage.
    pub storage: &'static str,
    /// URL.
    pub http: &'static str,
}

impl CodeStyle {
    /// Toutes les organisations.
    pub const ALL: [Self; 2] = [Self::NTiers, Self::Hexagonal];

    /// Nom employé dans le manifeste.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::NTiers => "n-tiers",
            Self::Hexagonal => "hexagonal",
        }
    }

    /// Nom affiché aux personnes.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::NTiers => "N-tiers",
            Self::Hexagonal => "Hexagonal",
        }
    }

    /// Dossiers de cette organisation.
    #[must_use]
    pub const fn layout(self) -> Layout {
        match self {
            Self::NTiers => Layout {
                model: "models",
                service: "services",
                storage: "repositories",
                http: "controllers",
            },
            Self::Hexagonal => Layout {
                model: "domain",
                service: "application",
                storage: "adapters/persistence",
                http: "adapters/http",
            },
        }
    }
}
