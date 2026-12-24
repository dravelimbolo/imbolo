//! Ce que chaque partie du projet a le droit d'utiliser.

use std::path::PathBuf;

use imbolo_manifest::{Deployment, Manifest};

use crate::layers::{self, TECHNICAL};

/// Partie du projet soumise à des règles.
pub(crate) struct Scope<'a> {
    name: &'a str,
    manifest: &'a Manifest,
    is_contract: bool,
}

impl<'a> Scope<'a> {
    pub fn module(name: &'a str, manifest: &'a Manifest) -> Self {
        Self {
            name,
            manifest,
            is_contract: false,
        }
    }

    pub fn contract(name: &'a str, manifest: &'a Manifest) -> Self {
        Self {
            name,
            manifest,
            is_contract: true,
        }
    }

    pub fn directory(&self) -> PathBuf {
        let parent = if self.is_contract {
            "contracts"
        } else {
            "modules"
        };
        PathBuf::from(parent).join(self.name)
    }

    /// Vérifie l'usage d'une crate, quel que soit le fichier.
    pub fn refuse_crate(&self, used: &str) -> Option<String> {
        let used = used.replace('-', "_");
        let modules = self.manifest.modules();
        if modules.contains_key(&used) && used != self.name {
            let is_monolith = self.manifest.architecture().deployment == Deployment::Monolith;
            if is_monolith && !self.is_contract {
                return self.refuse_undeclared(&used);
            }
            return Some(format!(
                "« {} » utilise directement le module « {used} » ; passer par son contrat {used}-contract",
                self.name
            ));
        }
        if self.is_contract {
            return TECHNICAL.contains(&used.as_str()).then(|| {
                format!(
                    "le contrat « {} » expose la bibliothèque technique {used}",
                    self.name
                )
            });
        }
        let target = used
            .strip_suffix("_contract")
            .filter(|m| modules.contains_key(*m))?;
        // Un abonné lit les événements dans la crate de contrat de l'émetteur.
        let listened = &modules[self.name].listens_to;
        if listened.iter().any(|name| name == target) {
            return None;
        }
        self.refuse_undeclared(target)
    }

    /// Un module appelé doit être déclaré, quel que soit le déploiement.
    fn refuse_undeclared(&self, target: &str) -> Option<String> {
        let declared = &self.manifest.modules()[self.name].depends_on;
        (target != self.name && !declared.iter().any(|d| d == target)).then(|| {
            format!(
                "ajouter « {target} » à modules.{}.depend_de dans fw.toml",
                self.name
            )
        })
    }

    /// Vérifie un chemin absolu utilisé depuis un fichier d'une couche.
    pub fn refuse_path(&self, layer: &str, path: &[String]) -> Option<String> {
        let first = path.first()?;
        let rule = self.layer(layer);
        if first != "crate" {
            if rule.is_some_and(|rule| rule.crates.contains(&first.as_str())) {
                return Some(format!("la couche {layer} ne doit pas utiliser {first}"));
            }
            return self.refuse_crate(first);
        }
        let target = path.get(1)?;
        rule?
            .layers
            .contains(&target.as_str())
            .then(|| format!("la couche {layer} ne doit pas dépendre de {target}"))
    }

    /// Signale un dossier qui appartient à une autre organisation que celle du projet.
    pub fn refuse_layer(&self, name: &str) -> Option<String> {
        if self.is_contract {
            return None;
        }
        let declared = self.manifest.architecture().code;
        let found = layers::foreign(declared, name)?;
        Some(format!(
            "« {name} » appartient à l'organisation {}, mais fw.toml déclare {}",
            found.as_str(),
            declared.as_str()
        ))
    }

    fn layer(&self, name: &str) -> Option<&'static layers::Layer> {
        let style = self.manifest.architecture().code;
        layers::find(style, name).filter(|_| !self.is_contract)
    }
}
