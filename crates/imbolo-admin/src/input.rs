//! Saisies d'un formulaire et choix qu'elles proposent.

use imbolo_runtime::Result;
use imbolo_runtime::input::{Choice, FormState};
use imbolo_runtime::page::{Frame, Visit};

use crate::Admin;
use crate::resource::{Field, Kind, Resource};

const MAXIMUM_BUTTONS: usize = 6;
/// Longue liste. Au-delà, les noms absents ne sont plus demandés un par un.
const MAXIMUM_NAMES: usize = 50;

/// Saisie d'un champ, avec ses choix et l'erreur éventuelle.
pub(crate) struct Input {
    pub(crate) field: &'static Field,
    pub(crate) value: String,
    pub(crate) error: String,
    pub(crate) options: Vec<Choices>,
}

/// Forme d'une saisie.
pub(crate) enum Shape {
    /// Une case à cocher.
    Checkbox,
    /// Une valeur parmi plusieurs.
    List,
    /// Plusieurs valeurs à cocher.
    Checkboxes,
    /// Plusieurs lignes de texte.
    Area,
    /// Une ligne.
    Line,
}

/// Valeur proposée.
pub(crate) struct Choices {
    pub(crate) value: String,
    pub(crate) label: String,
    pub(crate) is_chosen: bool,
}

impl Input {
    /// Lit les choix d'un lien dans l'API, où l'élément déjà choisi est toujours proposé.
    pub(crate) async fn read(
        admin: &Admin,
        resource: &Resource,
        field: &'static Field,
        form: &FormState,
        visit: &Visit,
        frame: &Frame,
    ) -> Result<Self> {
        let value = form.value(field.name).to_owned();
        let reader = admin.0.settings.reader(resource, frame);
        let options = match field.kind {
            Kind::Choice(values) => values
                .iter()
                .map(|known| Choices {
                    value: (*known).to_owned(),
                    label: reader.choice(field, known),
                    is_chosen: value == *known,
                })
                .collect(),
            Kind::Boolean => [("true", true), ("false", false)]
                .map(|(known, shown)| Choices {
                    value: known.to_owned(),
                    label: frame.shown(shown),
                    is_chosen: value == known || (shown && value == "on"),
                })
                .into(),
            Kind::Link(_) | Kind::Links(_) => {
                let links = Links {
                    admin,
                    visit,
                    path: format!("{}/choix/{}", resource.api, field.name),
                };
                links.choices(form.ids(field.name)).await?
            }
            _ => Vec::new(),
        };
        Ok(Self {
            field,
            value,
            error: form.error(field.name).to_owned(),
            options,
        })
    }

    /// Type HTML de la saisie. Le sélecteur de couleur ne sait pas rester vide.
    pub(crate) const fn kind(&self) -> &'static str {
        match self.field.kind {
            Kind::Email => "email",
            Kind::Url => "url",
            Kind::Phone => "tel",
            Kind::Integer | Kind::Decimal(_) => "number",
            Kind::Date => "date",
            Kind::Time => "time",
            Kind::Instant => "datetime-local",
            Kind::Color if self.field.is_required => "color",
            _ => "text",
        }
    }

    /// Pas d'un nombre à virgule. Une heure accepte les secondes.
    pub(crate) fn step(&self) -> String {
        match self.field.kind {
            Kind::Decimal(0) => "1".to_owned(),
            Kind::Decimal(scale) => format!("0.{:0>width$}", 1, width = scale as usize),
            Kind::Time | Kind::Instant => "any".to_owned(),
            _ => String::new(),
        }
    }

    /// Aide choisie, sinon la forme attendue quand elle ne se devine pas.
    pub(crate) fn help(&self, frame: &Frame) -> String {
        if !self.field.hint.is_empty() {
            return frame.t(self.field.hint);
        }
        match self.field.kind {
            Kind::Slug => frame.t("Minuscules, chiffres et tirets"),
            Kind::Color if !self.field.is_required => frame.t("Une couleur comme #0f5c4a"),
            Kind::Instant => frame.t(frame.zone.help()),
            _ => String::new(),
        }
    }

    pub(crate) const fn shape(&self) -> Shape {
        match self.field.kind {
            Kind::Boolean if self.field.is_required => Shape::Checkbox,
            Kind::Boolean | Kind::Choice(_) | Kind::Link(_) => Shape::List,
            Kind::Links(_) => Shape::Checkboxes,
            Kind::LongText => Shape::Area,
            _ => Shape::Line,
        }
    }

    /// Au-delà de quelques valeurs, une liste déroulante se parcourt mieux que des boutons.
    pub(crate) const fn has_buttons(&self) -> bool {
        !self.options.is_empty() && self.options.len() <= MAXIMUM_BUTTONS
    }
}

/// Choix d'un lien, lus dans l'API.
struct Links<'a> {
    admin: &'a Admin,
    visit: &'a Visit,
    path: String,
}

impl Links<'_> {
    /// L'API borne ses choix. Un élément lié au-delà est ajouté : absent du formulaire, il
    /// serait détaché à l'enregistrement.
    async fn choices(&self, chosen: Vec<i64>) -> Result<Vec<Choices>> {
        let mut known = self.read("").await?;
        let missing = |known: &[Choice], id| known.iter().all(|choice| choice.id != id);
        for (rank, id) in chosen.iter().enumerate() {
            if !missing(&known, *id) {
                continue;
            }
            if rank < MAXIMUM_NAMES {
                let found = self.read(&format!("?current={id}")).await?;
                known.extend(found.into_iter().filter(|choice| choice.id == *id));
            }
            if missing(&known, *id) {
                let label = format!("n° {id}");
                known.push(Choice { id: *id, label });
            }
        }
        // Dans une longue liste, les éléments déjà choisis se voient sans défiler.
        if known.len() > MAXIMUM_NAMES {
            known.sort_by_key(|choice| !chosen.contains(&choice.id));
        }
        let choices = known.into_iter().map(|choice| Choices {
            is_chosen: chosen.contains(&choice.id),
            value: choice.id.to_string(),
            label: choice.label,
        });
        Ok(choices.collect())
    }

    async fn read(&self, query: &str) -> Result<Vec<Choice>> {
        let path = format!("{}{query}", self.path);
        let answer = self.admin.0.site.read(self.visit, &path).await?;
        let entries = answer.content.as_array().cloned().unwrap_or_default();
        let choices = entries.iter().filter_map(|entry| {
            Some(Choice {
                id: entry["id"].as_i64()?,
                label: entry["label"].as_str()?.to_owned(),
            })
        });
        Ok(choices.collect())
    }
}
