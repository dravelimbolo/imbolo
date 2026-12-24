//! Choix du projet, lus dans `fw.toml`. Fichier généré par fw, ne pas modifier.

/// Ce que montre la page de bienvenue.
pub struct Project {
    /// Nom de l'application.
    pub name: &'static str,
    /// Version d'Imbolo qui a écrit ce fichier.
    pub version: &'static str,
    /// Architecture de déploiement.
    pub deployment: &'static str,
    /// Organisation du code.
    pub code: &'static str,
    /// Bases de données.
    pub database: &'static str,
}

/// Ce projet.
pub const PROJECT: Project = Project {
    name: "boutique",
    version: "0.1.0",
    deployment: "Monolithe modulaire",
    code: "Hexagonal",
    database: "Aucune",
};
