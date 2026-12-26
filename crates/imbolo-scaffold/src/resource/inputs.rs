//! Saisie d'un champ : type HTML, pas et aide.

use super::{Field, FieldType, TextFormat};

/// Aide à traduire, avec les nombres qu'elle contient.
pub(super) struct Help {
    text: String,
    values: Vec<(&'static str, i64)>,
}

impl Help {
    fn plain(text: &str) -> Self {
        Self {
            text: text.to_owned(),
            values: Vec::new(),
        }
    }

    /// Texte complet : le serveur retrouve ses nombres pour le traduire.
    pub(super) fn filled(&self) -> String {
        let values = self.values.iter();
        values.fold(self.text.clone(), |text, (name, value)| {
            text.replace(&format!("{{{name}}}"), &value.to_string())
        })
    }

    /// Appel de `t` dans un client, avec ce guillemet.
    pub(super) fn call(&self, quote: char) -> String {
        let values = self.values.iter();
        let values: Vec<_> = values
            .map(|(name, value)| format!("{name}: {value}"))
            .collect();
        let values = if values.is_empty() {
            String::new()
        } else {
            format!(", {{ {} }}", values.join(", "))
        };
        format!("t({quote}{}{quote}{values})", self.text)
    }
}

impl Field {
    /// Vrai pour un texte court et obligatoire, qui peut représenter l'élément dans un lien.
    pub(super) fn is_name(&self) -> bool {
        let format = self.details.format;
        self.kind == FieldType::Text
            && !self.optional
            && !matches!(
                format,
                TextFormat::Long | TextFormat::Color | TextFormat::Choice
            )
    }

    /// Un long texte se lit dans la fiche, pas dans la liste.
    pub(super) fn is_listed(&self) -> bool {
        !self.is_format(TextFormat::Long)
    }

    /// Une case, un oui ou non et un lien n'ont pas d'aide.
    pub(super) const fn shows_hint(&self) -> bool {
        !matches!(self.kind, FieldType::Boolean | FieldType::Link)
    }

    /// Aide affichée sous le libellé : celle choisie, sinon les limites utiles à connaître.
    pub(super) fn help(&self) -> Option<Help> {
        if let Some(hint) = &self.details.hint {
            return Some(Help::plain(hint));
        }
        match self.kind {
            FieldType::Integer => Some(self.number_help("Nombre entier")),
            FieldType::Decimal => Some(self.number_help("Nombre à virgule")),
            FieldType::Text => match self.details.format {
                TextFormat::Color if self.optional => {
                    Some(Help::plain("Une couleur comme #0f5c4a"))
                }
                TextFormat::Slug => Some(Help::plain("Minuscules, chiffres et tirets")),
                TextFormat::Url => Some(Help::plain("Une adresse qui commence par https://")),
                _ => None,
            },
            _ => None,
        }
    }

    fn number_help(&self, name: &str) -> Help {
        let (limits, values) = match (self.details.minimum, self.details.maximum) {
            (None, None) => ("", Vec::new()),
            (Some(minimum), Some(maximum)) => (
                ", de {minimum} à {maximum}",
                vec![("minimum", minimum), ("maximum", maximum)],
            ),
            (Some(minimum), None) => (", {minimum} au minimum", vec![("minimum", minimum)]),
            (None, Some(maximum)) => (", {maximum} au maximum", vec![("maximum", maximum)]),
        };
        let text = format!("{name}{limits}");
        Help { text, values }
    }

    /// Pas de la saisie : sans lui, le navigateur refuse les chiffres après la virgule.
    pub(super) fn step(&self) -> Option<String> {
        let scale = self.details.scale() as usize;
        (self.kind == FieldType::Decimal).then(|| format!("0.{:0>scale$}", 1))
    }

    /// Type HTML d'une saisie.
    pub(super) const fn input_type(&self) -> Option<&'static str> {
        match self.kind {
            FieldType::Integer | FieldType::Decimal => Some("number"),
            FieldType::Time => Some("time"),
            FieldType::Date => Some("date"),
            FieldType::Instant => Some("datetime-local"),
            FieldType::Boolean | FieldType::Link | FieldType::Links => None,
            FieldType::Text => match self.details.format {
                TextFormat::Email => Some("email"),
                TextFormat::Url => Some("url"),
                TextFormat::Phone => Some("tel"),
                // Le sélecteur du navigateur a toujours une couleur : il ne sait pas rester vide.
                TextFormat::Color if !self.optional => Some("color"),
                _ => None,
            },
        }
    }
}
