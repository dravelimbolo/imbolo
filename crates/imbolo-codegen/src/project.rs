//! Choix du projet, affichés par sa page de bienvenue.
//!
//! Ils sont relus dans `fw.toml` à chaque génération : une évolution ne les rend pas faux.

use std::collections::BTreeSet;
use std::path::Path;

use imbolo_manifest::{Database, Manifest};

use crate::wiring::HEADER;
use crate::{CodegenError, administration, application_name};

pub(crate) const PATH: &str = "interface/src/project.rs";

pub(crate) struct Project {
    name: String,
    deployment: &'static str,
    code: &'static str,
    database: String,
    has_administration: bool,
}

impl Project {
    pub(crate) fn read(root: &Path, manifest: &Manifest) -> Result<Self, CodegenError> {
        let architecture = manifest.architecture();
        Ok(Self {
            name: application_name(root)?,
            deployment: architecture.deployment.label(),
            code: architecture.code.label(),
            database: databases(manifest),
            has_administration: administration::is_installed(root),
        })
    }

    /// Textes à écrire, avec leur explication.
    fn facts(&self) -> [(&'static str, &'static str, &str); 5] {
        [
            ("name", "Nom de l'application.", &self.name),
            (
                "version",
                "Version d'Imbolo qui a écrit ce fichier.",
                env!("CARGO_PKG_VERSION"),
            ),
            (
                "deployment",
                "Architecture de déploiement.",
                self.deployment,
            ),
            ("code", "Organisation du code.", self.code),
            ("database", "Bases de données.", &self.database),
        ]
    }

    pub(crate) fn rust(&self) -> String {
        let facts = self.facts();
        let fields = facts.map(|(name, help, _)| format!("/// {help}\npub {name}: &'static str,"));
        let values = facts.map(|(name, _, value)| format!("{name}: {value:?},"));
        format!(
            "//! Choix du projet, lus dans `fw.toml`. {HEADER}\n\n/// Ce que montre la page de bienvenue.\npub struct Project {{ {}\n/// Vrai si le projet a son espace d'administration.\npub has_administration: bool, }}\n\n/// Ce projet.\npub const PROJECT: Project = Project {{ {} has_administration: {}, }};\n",
            fields.join("\n"),
            values.concat(),
            self.has_administration
        )
    }

    pub(crate) fn typescript(&self) -> String {
        let facts = self.facts();
        let fields = facts.map(|(name, help, value)| {
            // Un nom et un libellé n'ont ni guillemet ni caractère de contrôle.
            format!("  /** {help} */\n  {name}: {value:?},\n")
        });
        format!(
            "// {HEADER}\n\n/** Choix du projet, lus dans fw.toml. */\nexport const project = {{\n{}}};\n",
            fields.concat()
        )
    }
}

/// Bases des modules, sinon celle des prochains modules.
fn databases(manifest: &Manifest) -> String {
    let modules = manifest.modules().values();
    let mut found: BTreeSet<_> = modules
        .filter_map(|module| module.database)
        .map(Database::label)
        .collect();
    if found.is_empty() {
        found.extend(manifest.defaults().database.map(Database::label));
    }
    if found.is_empty() {
        return "Aucune".to_owned();
    }
    Vec::from_iter(found).join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(manifest: &str) -> String {
        databases(&Manifest::parse(manifest).unwrap())
    }

    #[test]
    fn montre_les_bases_des_modules_avant_celle_par_defaut() {
        let base =
            "schema = 1\n[architecture]\ncode = \"hexagonal\"\ndeploiement = \"monolithe\"\n";
        assert_eq!(shown(base), "Aucune");
        let base = format!("{base}[defaults]\ndatabase = \"sqlite\"\n");
        assert_eq!(shown(&base), "SQLite");
        let modules = "[modules.a]\ndatabase = \"postgres\"\n[modules.b]\ndatabase = \"mysql\"\n[modules.c]\ndatabase = \"mysql\"\n";
        assert_eq!(shown(&format!("{base}{modules}")), "MySQL, PostgreSQL");
    }
}
