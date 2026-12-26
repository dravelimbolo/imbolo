//! Erreurs présentées au développeur.

use crate::SCHEMA_VERSION;

/// Raison du refus d'un manifeste.
#[derive(Debug, thiserror::Error)]
pub enum ManifestError {
    /// Syntaxe incorrecte ou champ invalide, avec sa position.
    #[error("fw.toml est invalide : {0}")]
    Read(#[from] toml_edit::de::Error),
    /// Syntaxe TOML incorrecte.
    #[error("fw.toml est invalide : {0}")]
    Syntax(#[from] toml_edit::TomlError),
    /// Format produit par une autre version de l'outil.
    #[error("schema : version {0} non prise en charge, version attendue {SCHEMA_VERSION}")]
    UnsupportedSchema(u32),
    /// Nom qui ne peut pas devenir un module Rust.
    #[error(
        "modules.{0} : nom invalide, utiliser des minuscules, des chiffres et _ en commençant par une lettre"
    )]
    InvalidName(String),
    /// Nom dont l'adresse est déjà prise par l'application.
    #[error("modules.{0} : l'adresse /{0} est réservée, choisir un autre nom")]
    ReservedAddress(String),
    /// Dépendance vers un module absent.
    #[error("modules.{module}.depend_de : le module « {dependency} » n'existe pas")]
    UnknownDependency {
        /// Module qui déclare la dépendance.
        module: String,
        /// Module introuvable.
        dependency: String,
    },
    /// Modules qui dépendent les uns des autres en boucle.
    #[error("modules : dépendance circulaire {}", .0.join(" -> "))]
    Cycle(Vec<String>),
    /// Module déjà déclaré.
    #[error("le module « {0} » existe déjà dans fw.toml")]
    DuplicateModule(String),
    /// Ressource déjà déclarée.
    #[error("la ressource « {0} » existe déjà dans ce module")]
    DuplicateResource(String),
    /// Interface déjà choisie.
    #[error("l'interface « {0} » existe déjà dans fw.toml")]
    DuplicateInterface(&'static str),
    /// Interface sans aucun écran, ou répétée.
    #[error("interface.clients : indiquer chaque interface une seule fois, ou retirer la section")]
    InvalidInterfaces,
    /// Syntaxe choisie pour des pages absentes.
    #[error("interface.gabarits : la syntaxe de Vue demande des pages du serveur")]
    SyntaxWithoutPages,
    /// Langue mal écrite ou répétée.
    #[error("langues : « {0} » est mal écrit ou répété ; écrire par exemple fr, en ou pt-BR")]
    InvalidLanguage(String),
    /// Fuseau choisi pour des pages absentes.
    #[error("interface.fuseau : ce réglage demande des pages du serveur")]
    ZoneWithoutPages,
    /// Fuseau absent de la base mondiale des fuseaux.
    #[error("interface.fuseau : « {0} » est inconnu ; écrire un nom comme Europe/Paris")]
    UnknownZone(String),
    /// Plusieurs clients séparés.
    #[error("interface.clients : un seul client séparé est possible, à côté de serveur")]
    SeveralClients,
    /// Base réservée à un module choisi.
    #[error(
        "defaults.database : mongodb se choisit pour un module, avec fw generate resource … --database mongodb"
    )]
    DocumentsByDefault,
    /// Module fourni dont les tables sont en SQL.
    #[error("modules.{0}.database : ce module demande sqlite, postgres ou mysql")]
    DocumentsRefused(String),
    /// Module demandé mais absent.
    #[error("le module « {0} » n'existe pas dans fw.toml")]
    UnknownModule(String),
    /// Abonnement impossible.
    #[error("modules.{module}.ecoute « {emitter} » : {reason}")]
    InvalidListener {
        /// Module abonné.
        module: String,
        /// Module écouté.
        emitter: String,
        /// Explication et correction.
        reason: &'static str,
    },
    /// Nom pris par un autre processus du déploiement.
    #[error(
        "le module {0} ne peut pas devenir un service : ce nom désigne déjà un processus du déploiement"
    )]
    ReservedService(String),
}
