//! Lecture, validation et modification de `fw.toml`.
//!
//! Le document d'origine est conservé : les commentaires et la mise en forme
//! survivent à une modification.

mod error;
mod model;
mod validation;

pub use error::ManifestError;
pub use model::{
    Architecture, CodeStyle, Database, Defaults, Deployment, Execution, Interface, InterfaceKind,
    Layout, Limits, Module, TemplateSyntax, Theme, TransactionStrategy,
};

use std::collections::BTreeMap;
use std::fmt;

use toml_edit::{DocumentMut, Item, Table, value};

/// Nom du fichier à la racine d'un projet.
pub const FILE_NAME: &str = "fw.toml";
/// Version du format comprise par cet outil.
pub const SCHEMA_VERSION: u32 = 1;

/// Manifeste valide d'un projet.
#[derive(Debug, Clone)]
pub struct Manifest {
    content: model::Content,
    document: DocumentMut,
}

impl Manifest {
    /// Analyse puis valide le texte d'un manifeste.
    ///
    /// # Errors
    ///
    /// Renvoie une erreur si la syntaxe, un champ ou une dépendance est invalide.
    pub fn parse(text: &str) -> Result<Self, ManifestError> {
        let content: model::Content = toml_edit::de::from_str(text)?;
        validation::validate(&content)?;
        let document = text.parse::<DocumentMut>()?;
        Ok(Self { content, document })
    }

    /// Architecture générale du projet.
    #[must_use]
    pub fn architecture(&self) -> &Architecture {
        &self.content.architecture
    }

    /// Choix repris par les nouveaux modules.
    #[must_use]
    pub fn defaults(&self) -> &Defaults {
        &self.content.defaults
    }

    /// Limites de taille et de complexité.
    #[must_use]
    pub fn limits(&self) -> &Limits {
        &self.content.limits
    }

    /// Écrans du projet, ou `None` s'il ne fournit que des API.
    #[must_use]
    pub fn interface(&self) -> Option<&Interface> {
        self.content.interface.as_ref()
    }

    /// Indique si le projet présente ses écrans de cette façon.
    #[must_use]
    pub fn has_interface(&self, kind: InterfaceKind) -> bool {
        self.interface()
            .is_some_and(|interface| interface.clients.contains(&kind))
    }

    /// Client séparé du projet, dans le dossier `client`.
    #[must_use]
    pub fn client(&self) -> Option<InterfaceKind> {
        let clients = self.interface()?.clients.iter();
        clients.copied().find(|kind| kind.is_client())
    }

    /// Ajoute une façon de présenter les écrans. Celles déjà présentes sont gardées.
    ///
    /// # Errors
    ///
    /// Renvoie une erreur si elle est déjà présente.
    pub fn add_interface(
        &mut self,
        kind: InterfaceKind,
        theme: Theme,
    ) -> Result<(), ManifestError> {
        if self.has_interface(kind) {
            return Err(ManifestError::DuplicateInterface(kind.as_str()));
        }
        let mut document = self.document.clone();
        if self.interface().is_none() {
            let mut table = Table::new();
            table["clients"] = value(toml_edit::Array::new());
            table["theme"] = value(theme.as_str());
            document["interface"] = Item::Table(table);
        }
        if let Some(clients) = document["interface"]["clients"].as_array_mut() {
            clients.push(kind.as_str());
        }
        *self = Self::parse(&document.to_string())?;
        Ok(())
    }

    /// Change l'apparence des écrans.
    ///
    /// # Errors
    ///
    /// Renvoie une erreur si le projet n'a pas d'écrans.
    pub fn set_theme(&mut self, theme: Theme) -> Result<(), ManifestError> {
        if self.interface().is_none() {
            return Err(ManifestError::InvalidInterfaces);
        }
        let mut document = self.document.clone();
        document["interface"]["theme"] = value(theme.as_str());
        *self = Self::parse(&document.to_string())?;
        Ok(())
    }

    /// Syntaxe des pages du serveur.
    #[must_use]
    pub fn template_syntax(&self) -> TemplateSyntax {
        self.interface()
            .map_or_else(TemplateSyntax::default, |interface| interface.syntax)
    }

    /// Langues proposées, celle par défaut en premier. Vide si le projet n'en a qu'une.
    #[must_use]
    pub fn languages(&self) -> &[String] {
        &self.content.languages
    }

    /// Fuseau des pages du serveur. `None` les laisse en UTC.
    #[must_use]
    pub fn zone(&self) -> Option<&str> {
        self.interface()?.zone.as_deref()
    }

    /// Choisit la syntaxe des prochaines pages du serveur.
    ///
    /// # Errors
    ///
    /// Renvoie une erreur si le projet n'a pas de pages du serveur.
    pub fn set_template_syntax(&mut self, syntax: TemplateSyntax) -> Result<(), ManifestError> {
        if self.interface().is_none() {
            return Err(ManifestError::SyntaxWithoutPages);
        }
        let mut document = self.document.clone();
        document["interface"]["gabarits"] = value(syntax.as_str());
        *self = Self::parse(&document.to_string())?;
        Ok(())
    }

    /// Modules, triés par nom.
    #[must_use]
    pub fn modules(&self) -> &BTreeMap<String, Module> {
        &self.content.modules
    }

    /// Change le mode d'exécution d'un module sans toucher au reste du fichier.
    ///
    /// # Errors
    ///
    /// Renvoie une erreur si le module n'existe pas.
    pub fn set_execution(&mut self, name: &str, execution: Execution) -> Result<(), ManifestError> {
        validation::check_service_name(name, execution)?;
        self.module_mut(name)?.execution = execution;
        if execution == Execution::default() {
            if let Some(module) = self.document["modules"][name].as_table_like_mut() {
                module.remove("execution");
            }
        } else {
            self.document["modules"][name]["execution"] = value(execution.as_str());
        }
        Ok(())
    }

    /// Change le mode de déploiement du projet.
    pub fn set_deployment(&mut self, deployment: Deployment) {
        self.content.architecture.deployment = deployment;
        self.set_architecture("deploiement", deployment.as_str());
    }

    /// Change l'organisation du code.
    pub fn set_code(&mut self, code: CodeStyle) {
        self.content.architecture.code = code;
        self.set_architecture("code", code.as_str());
    }

    fn set_architecture(&mut self, key: &str, text: &str) {
        let item = &mut self.document["architecture"][key];
        let mut new = toml_edit::Value::from(text);
        if let Some(old) = item.as_value() {
            *new.decor_mut() = old.decor().clone();
        }
        *item = Item::Value(new);
    }

    /// Ajoute un module absent.
    ///
    /// # Errors
    ///
    /// Renvoie une erreur si le module existe déjà ou si son nom est refusé.
    pub fn add_module(&mut self, module: &str, database: Database) -> Result<(), ManifestError> {
        if self.content.modules.contains_key(module) {
            return Err(ManifestError::DuplicateModule(module.to_owned()));
        }
        let mut document = self.document.clone();
        let modules = modules_table(&mut document);
        modules[module] = Item::Table(Table::new());
        modules[module]["database"] = value(database.as_str());
        *self = Self::parse(&document.to_string())?;
        Ok(())
    }

    /// Reprend un module décrit dans un autre projet. Il s'exécute dans l'application.
    ///
    /// S'il a une base, elle est du type proposé par ce projet.
    ///
    /// # Errors
    ///
    /// Renvoie une erreur si le nom est pris, ou si le résultat est invalide.
    pub fn import_module(&mut self, name: &str, module: &Module) -> Result<(), ManifestError> {
        if self.content.modules.contains_key(name) {
            return Err(ManifestError::DuplicateModule(name.to_owned()));
        }
        let mut document = self.document.clone();
        let mut table = Table::new();
        if let Some(database) = module.database {
            let database = match self.defaults().database {
                Some(own) if database.is_relational() => own,
                _ => database,
            };
            table["database"] = value(database.as_str());
        }
        let lists = [
            ("depend_de", &module.depends_on),
            ("ecoute", &module.listens_to),
            ("resources", &module.resources),
        ];
        for (key, names) in lists.into_iter().filter(|(_, names)| !names.is_empty()) {
            table[key] = value(names.iter().collect::<toml_edit::Array>());
        }
        modules_table(&mut document)[name] = Item::Table(table);
        *self = Self::parse(&document.to_string())?;
        Ok(())
    }

    /// Ajoute une ressource, et son module s'il n'existe pas encore.
    ///
    /// # Errors
    ///
    /// Renvoie une erreur si la ressource est déjà présente ou si le résultat est invalide.
    pub fn add_resource(
        &mut self,
        module: &str,
        resource: &str,
        database: Database,
    ) -> Result<(), ManifestError> {
        let known = self.content.modules.get(module);
        let is_new = known.is_none();
        if known.is_some_and(|m| m.resources.iter().any(|name| name == resource)) {
            return Err(ManifestError::DuplicateResource(resource.to_owned()));
        }
        if is_new {
            self.add_module(module, database)?;
        }
        let mut document = self.document.clone();
        let resources = &mut document["modules"][module]["resources"];
        if resources.is_none() {
            *resources = value(toml_edit::Array::new());
        }
        if let Some(list) = resources.as_array_mut() {
            list.push(resource);
        }
        *self = Self::parse(&document.to_string())?;
        Ok(())
    }

    /// Enregistre la décision prise pour une transaction partagée.
    ///
    /// # Errors
    ///
    /// Renvoie une erreur si le module n'existe pas.
    pub fn set_transaction(
        &mut self,
        module: &str,
        transaction: &str,
        strategy: TransactionStrategy,
    ) -> Result<(), ManifestError> {
        self.module_mut(module)?
            .transactions
            .insert(transaction.to_owned(), strategy);
        let decisions = &mut self.document["modules"][module]["transactions"];
        if decisions.is_none() {
            *decisions = Item::Table(Table::new());
        }
        decisions[transaction] = value(strategy.as_str());
        Ok(())
    }

    /// Retire la stratégie d'une transaction redevenue locale.
    ///
    /// # Errors
    ///
    /// Renvoie une erreur si le module n'existe pas.
    pub fn clear_transaction(
        &mut self,
        module: &str,
        transaction: &str,
    ) -> Result<(), ManifestError> {
        self.module_mut(module)?.transactions.remove(transaction);
        let Some(table) = self.document["modules"][module].as_table_like_mut() else {
            return Ok(());
        };
        let decisions = table.get_mut("transactions");
        if let Some(decisions) = decisions.and_then(Item::as_table_like_mut) {
            decisions.remove(transaction);
            if decisions.is_empty() {
                table.remove("transactions");
            }
        }
        Ok(())
    }

    fn module_mut(&mut self, name: &str) -> Result<&mut Module, ManifestError> {
        let module = self.content.modules.get_mut(name);
        module.ok_or_else(|| ManifestError::UnknownModule(name.to_owned()))
    }
}

impl fmt::Display for Manifest {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.document.fmt(formatter)
    }
}

fn modules_table(document: &mut DocumentMut) -> &mut Item {
    document.entry("modules").or_insert_with(|| {
        let mut table = Table::new();
        table.set_implicit(true);
        Item::Table(table)
    })
}
