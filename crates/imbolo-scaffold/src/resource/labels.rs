//! Libellés affichés, quand le nom employé par le code ne suffit pas : « Échéance » pour `echeance`.

use std::str::FromStr;

use super::{Resource, pages};
use crate::ScaffoldError;

const MAXIMUM_LENGTH: usize = 80;
/// Ces caractères ont un sens dans une page, un écran, une traduction ou un commentaire du code.
const REFUSED: [char; 11] = ['"', '\\', '`', '{', '}', '<', '>', '&', '|', '$', '='];

/// Libellé choisi, écrit `echeance=Échéance`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Label {
    /// Champ, nom de la ressource ou pluriel.
    pub name: String,
    /// Texte affiché.
    pub text: String,
}

impl FromStr for Label {
    type Err = String;

    fn from_str(argument: &str) -> Result<Self, Self::Err> {
        let (name, text) = argument.split_once('=').ok_or_else(|| {
            format!("libellé « {argument} » : écrire nom=texte, par exemple echeance=Échéance")
        })?;
        // L'apostrophe droite termine un texte dans une page à la syntaxe de Vue.
        let text = text.trim().replace('\'', "’");
        let is_refused = |c: char| c.is_control() || REFUSED.contains(&c);
        if text.is_empty() || text.chars().count() > MAXIMUM_LENGTH || text.contains(is_refused) {
            return Err(format!(
                "libellé de « {name} » : écrire 1 à {MAXIMUM_LENGTH} caractères, sans {}",
                REFUSED.map(String::from).join(" ")
            ));
        }
        Ok(Self {
            name: name.to_owned(),
            text,
        })
    }
}

/// Libellés de la ressource. Sans choix, ils viennent de ses noms.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Labels {
    pub(super) singular: Option<String>,
    pub(super) plural: Option<String>,
}

impl Resource {
    /// Nom affiché d'un élément.
    pub(super) fn label(&self) -> String {
        let default = || pages::label(&self.snake_name());
        self.labels.singular.clone().unwrap_or_else(default)
    }

    /// Titre de la liste.
    pub(super) fn title(&self) -> String {
        let default = || pages::label(&self.plural);
        self.labels.plural.clone().unwrap_or_else(default)
    }

    /// Applique les libellés choisis.
    ///
    /// # Errors
    ///
    /// Un nom ne désigne rien, ou désigne à la fois un champ et la ressource.
    pub fn set_labels(&mut self, labels: &[Label]) -> Result<(), ScaffoldError> {
        for label in labels {
            let mut places = self.places(&label.name);
            let [place] = places.as_mut_slice() else {
                let reason = if places.is_empty() {
                    "ne désigne ni un champ, ni la ressource, ni son pluriel"
                } else {
                    "désigne plusieurs éléments"
                };
                let message = format!("libellé : « {} » {reason}", label.name);
                return Err(ScaffoldError::InvalidResource(message));
            };
            **place = Some(label.text.clone());
        }
        Ok(())
    }

    /// Applique les aides choisies, affichées sous le libellé d'un champ.
    ///
    /// # Errors
    ///
    /// Un nom ne désigne aucun champ qui peut montrer une aide.
    pub fn set_hints(&mut self, hints: &[Label]) -> Result<(), ScaffoldError> {
        for hint in hints {
            let mut fields = self.fields.iter_mut();
            let field = fields.find(|field| field.base() == hint.name && field.shows_hint());
            let Some(field) = field else {
                let message = format!(
                    "aide : « {} » ne désigne pas un texte, un nombre ou une date",
                    hint.name
                );
                return Err(ScaffoldError::InvalidResource(message));
            };
            field.details.hint = Some(hint.text.clone());
        }
        Ok(())
    }

    fn places(&mut self, name: &str) -> Vec<&mut Option<String>> {
        let fields = self.fields.iter_mut().filter(|field| field.base() == name);
        let files = self.files.iter_mut().filter(|file| file.name == name);
        let mut places: Vec<_> = fields.map(|field| &mut field.label).collect();
        places.extend(files.map(|file| &mut file.label));
        if self.name == name {
            places.push(&mut self.labels.singular);
        }
        if self.plural == name {
            places.push(&mut self.labels.plural);
        }
        places
    }
}

const FIELD: &str = "Libellé : ";
const HINT: &str = "Aide : ";
const RESOURCE: &str = "Libellés : ";

/// Commentaire qui garde le libellé d'un champ. Un client ajouté plus tard le relit.
pub(super) fn field_comment(label: Option<&String>, hint: Option<&String>) -> String {
    let line = |prefix: &str, text: &String| format!("/// {prefix}{text}.\n");
    let label = label.map(|text| line(FIELD, text)).unwrap_or_default();
    label + &hint.map(|text| line(HINT, text)).unwrap_or_default()
}

pub(super) fn resource_comment(resource: &Resource) -> String {
    if resource.labels == Labels::default() {
        return String::new();
    }
    format!(
        "/// {RESOURCE}{} | {}.\n",
        resource.label(),
        resource.title()
    )
}

pub(super) fn read_field(comments: &[String]) -> Option<String> {
    read(comments, FIELD).map(ToOwned::to_owned)
}

pub(super) fn read_hint(comments: &[String]) -> Option<String> {
    read(comments, HINT).map(ToOwned::to_owned)
}

pub(super) fn read_resource(comments: &[String]) -> Labels {
    let names = read(comments, RESOURCE).and_then(|text| text.split_once(" | "));
    names.map_or_else(Labels::default, |(singular, plural)| Labels {
        singular: Some(singular.to_owned()),
        plural: Some(plural.to_owned()),
    })
}

/// Un commentaire modifié à la main ne doit pas casser le code d'un écran.
fn read<'a>(comments: &'a [String], prefix: &str) -> Option<&'a str> {
    let text = comments.iter().find_map(|text| text.strip_prefix(prefix))?;
    let text = text.strip_suffix('.').unwrap_or(text).trim();
    let is_valid = |text: &str| format!("nom={text}").parse::<Label>().is_ok();
    text.split(" | ").all(is_valid).then_some(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refuse_un_texte_qui_changerait_le_code() {
        for text in [
            "", " ", "a\"b", "{{ x }}", "<b>", "a|b", "a\nb", "a=b", "${x}",
        ] {
            assert!(format!("nom={text}").parse::<Label>().is_err(), "{text}");
        }
        assert!("nom".parse::<Label>().is_err());
        assert!(format!("nom={}", "é".repeat(81)).parse::<Label>().is_err());
        let label: Label = "fin=Date d'échéance".parse().unwrap();
        assert_eq!(label.text, "Date d’échéance");
    }

    #[test]
    fn relit_un_libelle_mais_pas_un_commentaire_casse() {
        let comments = |text: &str| vec![text.to_owned()];
        let kept = read_field(&comments("Libellé : Prix H.T.."));
        assert_eq!(kept.as_deref(), Some("Prix H.T."));
        assert_eq!(read_field(&comments("Libellé : a\"b.")), None);
        assert_eq!(read_field(&comments("Autre commentaire.")), None);
        let names = read_resource(&comments("Libellés : Tâche | Tâches."));
        assert_eq!(names.plural.as_deref(), Some("Tâches"));
    }
}
