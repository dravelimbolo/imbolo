//! Réglages choisis par le projet.

use std::collections::BTreeMap;

use imbolo_runtime::page::Frame;

use crate::icon::Icon;
use crate::resource::{Field, Resource};
use crate::value::Reader;

/// Colonnes montrées quand le projet n'en choisit pas.
const USUAL_COLUMNS: usize = 5;

/// Présentation de l'espace d'administration.
///
/// ```
/// use imbolo_admin::{Icon, Settings};
///
/// Settings::new().resource("catalogue.produits", |produits| {
///     produits
///         .icon(Icon::Package)
///         .columns(&["nom", "prix", "stock"])
///         .section("Prix et stock", &["prix", "stock"])
/// });
/// ```
#[derive(Debug, Clone, Default)]
#[must_use]
pub struct Settings {
    title: Option<&'static str>,
    resources: BTreeMap<&'static str, Presentation>,
}

/// Présentation d'une ressource.
#[derive(Debug, Clone, Default)]
#[must_use]
pub struct Presentation {
    icon: Icon,
    columns: &'static [&'static str],
    sections: Vec<(&'static str, &'static [&'static str])>,
    choices: Vec<(&'static str, &'static [(&'static str, &'static str)])>,
    alerts: Vec<(&'static str, &'static [&'static str])>,
}

impl Settings {
    /// Présentation habituelle.
    pub fn new() -> Self {
        Self::default()
    }

    /// Nom affiché en haut de l'espace. Sans lui, celui du projet.
    pub const fn title(mut self, title: &'static str) -> Self {
        self.title = Some(title);
        self
    }

    /// Présente une ressource, nommée comme `catalogue.produits`.
    pub fn resource(
        mut self,
        name: &'static str,
        present: impl FnOnce(Presentation) -> Presentation,
    ) -> Self {
        let known = self.resources.remove(name).unwrap_or_default();
        self.resources.insert(name, present(known));
        self
    }

    pub(crate) fn name(&self, project: &'static str) -> &'static str {
        self.title.unwrap_or(project)
    }

    /// Dessin choisi par le projet, vide sinon.
    pub(crate) fn icon(&self, resource: &Resource) -> &'static str {
        let known = self.resources.get(resource.name);
        known.map_or("", |known| known.icon.id())
    }

    /// Lit les valeurs d'une ressource avec les mots choisis par le projet.
    pub(crate) fn reader<'a>(&'a self, resource: &Resource, frame: &'a Frame) -> Reader<'a> {
        let known = self.resources.get(resource.name);
        Reader {
            frame,
            choices: known.map_or(&[], |known| &known.choices),
            alerts: known.map_or(&[], |known| &known.alerts),
        }
    }

    /// Colonnes de la liste. La première ouvre l'élément.
    pub(crate) fn columns(&self, resource: &Resource) -> Vec<&'static Field> {
        let chosen = self
            .resources
            .get(resource.name)
            .map_or(&[][..], |known| known.columns);
        if chosen.is_empty() {
            let fields = resource.fields.iter().filter(|field| field.is_listed());
            return fields.take(USUAL_COLUMNS).collect();
        }
        let fields = chosen.iter().filter_map(|name| resource.field(name));
        fields.collect()
    }

    /// Champs du formulaire, réunis sous leurs titres. Le premier groupe n'a pas de titre.
    pub(crate) fn sections(&self, resource: &Resource) -> Vec<(&'static str, Vec<&'static Field>)> {
        let sections = self
            .resources
            .get(resource.name)
            .map_or(&[][..], |known| &known.sections);
        let is_placed = |field: &Field| {
            sections
                .iter()
                .any(|(_, names)| names.contains(&field.name))
        };
        let others: Vec<_> = resource
            .inputs()
            .filter(|field| !is_placed(field))
            .collect();
        let named = sections.iter().map(|(title, names)| {
            let fields = names.iter().filter_map(|name| resource.input(name));
            (*title, fields.collect::<Vec<_>>())
        });
        let all = [("", others)].into_iter().chain(named);
        all.filter(|(_, fields)| !fields.is_empty()).collect()
    }

    /// Signale au démarrage un nom qui ne désigne rien.
    pub(crate) fn check(&self, resources: &[Resource]) {
        for (name, known) in &self.resources {
            match resources.iter().find(|resource| resource.name == *name) {
                Some(resource) => known.check(resource),
                None => tracing::warn!("administration : la ressource {name} n'existe pas"),
            }
        }
    }
}

impl Presentation {
    fn check(&self, resource: &Resource) {
        let warn = |field, reason| {
            tracing::warn!("administration : {}, {field} : {reason}", resource.name);
        };
        let choices = self.choices.iter().map(|(field, _)| field);
        let alerts = self.alerts.iter().map(|(field, _)| field);
        for field in self.columns.iter().chain(choices).chain(alerts) {
            if resource.field(field).is_none() {
                warn(field, "ce champ n'existe pas");
            }
        }
        for field in self.sections.iter().flat_map(|(_, names)| *names) {
            if resource.input(field).is_none() {
                warn(field, "ce champ n'est pas une saisie du formulaire");
            }
        }
    }

    /// Icône du menu.
    pub const fn icon(mut self, icon: Icon) -> Self {
        self.icon = icon;
        self
    }

    /// Colonnes de la liste, dans cet ordre. La première ouvre l'élément.
    pub const fn columns(mut self, names: &'static [&'static str]) -> Self {
        self.columns = names;
        self
    }

    /// Réunit des champs du formulaire sous un titre.
    pub fn section(mut self, title: &'static str, names: &'static [&'static str]) -> Self {
        self.sections.push((title, names));
        self
    }

    /// Mots affichés pour les valeurs d'un choix, comme `("epuise", "Épuisé")`.
    pub fn choice(
        mut self,
        field: &'static str,
        words: &'static [(&'static str, &'static str)],
    ) -> Self {
        self.choices.push((field, words));
        self
    }

    /// Valeurs d'un choix qui attendent une action, comme `&["a_preparer"]`. La liste les
    /// fait ressortir.
    pub fn alert(mut self, field: &'static str, values: &'static [&'static str]) -> Self {
        self.alerts.push((field, values));
        self
    }
}
