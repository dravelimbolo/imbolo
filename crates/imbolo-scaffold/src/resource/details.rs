//! Forme d'un texte et attributs d'un champ, écrits `courriel:email,unique` ou `note:int,min=1,max=5`.

use super::{Field, FieldType};

/// Forme attendue d'un texte.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum TextFormat {
    /// Une ligne.
    #[default]
    Plain,
    /// Plusieurs lignes.
    Long,
    /// Adresse électronique.
    Email,
    /// Adresse d'une page.
    Url,
    /// Numéro de téléphone.
    Phone,
    /// Couleur, comme `#0f5c4a`.
    Color,
    /// Nom qui sert dans une adresse.
    Slug,
    /// Une valeur parmi celles proposées.
    Choice,
}

/// Longueur que toutes les bases acceptent dans une colonne `string`.
const STRING: i64 = 255;
/// Un texte plus long dépasserait le type `TEXT` de `MySQL`, compté en octets.
const LONGEST: i64 = 16_000;
const MAXIMUM_CHOICES: usize = 50;
const MAXIMUM_CHOICE_LENGTH: usize = 40;

impl TextFormat {
    pub(super) const ALL: [(&'static str, Self); 8] = [
        ("text", Self::Plain),
        ("longtext", Self::Long),
        ("email", Self::Email),
        ("url", Self::Url),
        ("phone", Self::Phone),
        ("color", Self::Color),
        ("slug", Self::Slug),
        ("choice", Self::Choice),
    ];

    /// Longueur maximale sans attribut `max`, puis la plus grande que `max` peut demander.
    pub(super) const fn lengths(self) -> (i64, i64) {
        match self {
            Self::Plain => (STRING, STRING),
            Self::Long => (10_000, LONGEST),
            Self::Email => (254, 254),
            Self::Url => (500, 500),
            Self::Phone => (30, 30),
            Self::Color => (7, 7),
            Self::Slug => (100, STRING),
            Self::Choice => (40, 40),
        }
    }

    /// Longueur choisie par la personne, et non par la forme du texte.
    pub(super) const fn has_free_length(self) -> bool {
        matches!(self, Self::Plain | Self::Long | Self::Slug)
    }
}

/// Attributs d'un champ.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Details {
    /// Forme d'un texte.
    pub format: TextFormat,
    /// Plus petite valeur d'un nombre, ou longueur minimale d'un texte.
    pub minimum: Option<i64>,
    /// Plus grande valeur d'un nombre, ou longueur maximale d'un texte.
    pub maximum: Option<i64>,
    /// Chiffres après la virgule d'un nombre décimal.
    pub scale: Option<u32>,
    /// Valeur proposée dans un nouveau formulaire.
    pub default: Option<String>,
    /// Une valeur ne peut exister qu'une fois.
    pub is_unique: bool,
    /// Recherche accélérée.
    pub is_indexed: bool,
    /// Valeurs proposées par un choix.
    pub choices: Vec<String>,
    /// Aide affichée sous le libellé.
    pub hint: Option<String>,
}

impl Details {
    /// Lit le type d'un texte, comme `email` ou `choice=actif/suspendu`.
    pub(super) fn text(kind: &str) -> Option<Result<Self, String>> {
        let (name, choices) = match kind.split_once('=') {
            Some((name, choices)) => (name, Some(choices)),
            None => (kind, None),
        };
        let (_, format) = TextFormat::ALL.iter().find(|(known, _)| *known == name)?;
        let details = Self {
            format: *format,
            ..Self::default()
        };
        Some(match (format, choices) {
            (TextFormat::Choice, Some(choices)) => {
                read_choices(choices).map(|choices| Self { choices, ..details })
            }
            (TextFormat::Choice, None) => Err(
                "écrire les valeurs du choix, par exemple statut:choice=actif/suspendu".to_owned(),
            ),
            (_, Some(_)) => Err(format!("le type « {name} » ne prend pas de valeur")),
            (_, None) => Ok(details),
        })
    }

    /// Chiffres après la virgule : deux, comme pour un prix, sans autre choix.
    pub(super) fn scale(&self) -> u32 {
        self.scale.unwrap_or(2)
    }

    /// Longueur maximale d'un texte.
    pub(super) fn length(&self) -> i64 {
        self.maximum.unwrap_or(self.format.lengths().0)
    }

    /// Fonction de la colonne et sa longueur éventuelle.
    pub(super) fn column(&self) -> (&'static str, String) {
        match self.format {
            TextFormat::Long => ("text", String::new()),
            _ if self.format.lengths().0 > STRING => ("string_len", format!(", {}", self.length())),
            _ => ("string", String::new()),
        }
    }
}

fn read_choices(text: &str) -> Result<Vec<String>, String> {
    let choices: Vec<_> = text.split('/').map(ToOwned::to_owned).collect();
    let is_plain = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_';
    for (index, choice) in choices.iter().enumerate() {
        let is_valid = !choice.is_empty()
            && choice.len() <= MAXIMUM_CHOICE_LENGTH
            && choice.chars().all(is_plain);
        if !is_valid || choices[..index].contains(choice) {
            return Err(format!(
                "choix « {choice} » : écrire des valeurs différentes, en minuscules et sans accent, comme en_attente/payee"
            ));
        }
    }
    if !(2..=MAXIMUM_CHOICES).contains(&choices.len()) {
        return Err(format!(
            "un choix propose de 2 à {MAXIMUM_CHOICES} valeurs, séparées par /"
        ));
    }
    Ok(choices)
}

impl Field {
    /// Écrit le type et les attributs comme dans la commande. `None` si le type Rust suffit.
    pub(super) fn specification(&self) -> Option<String> {
        let details = &self.details;
        let mut parts = Vec::new();
        let mut kind = self.kind_name();
        if !details.choices.is_empty() {
            kind = format!("{kind}={}", details.choices.join("/"));
        }
        parts.push(kind);
        parts.extend(details.minimum.map(|value| format!("min={value}")));
        parts.extend(details.maximum.map(|value| format!("max={value}")));
        parts.extend(details.scale.map(|value| format!("scale={value}")));
        parts.extend(
            details
                .default
                .iter()
                .map(|value| format!("default={value}")),
        );
        parts.extend(details.is_unique.then(|| "unique".to_owned()));
        parts.extend(details.is_indexed.then(|| "index".to_owned()));
        let is_plain = details.format == TextFormat::Plain && parts.len() == 1;
        (!is_plain).then(|| parts.join(","))
    }

    fn kind_name(&self) -> String {
        if let Some(target) = &self.target {
            return target.name.clone();
        }
        let format = |(_, format): &&(&str, TextFormat)| *format == self.details.format;
        let name = match self.kind {
            FieldType::Text => TextFormat::ALL
                .iter()
                .find(format)
                .map_or("text", |kind| kind.0),
            FieldType::Integer | FieldType::Link | FieldType::Links => "int",
            FieldType::Decimal => "decimal",
            FieldType::Boolean => "bool",
            FieldType::Date => "date",
            FieldType::Time => "time",
            FieldType::Instant => "datetime",
        };
        name.to_owned()
    }
    /// Vrai pour un texte de cette forme.
    pub(super) fn is_format(&self, format: TextFormat) -> bool {
        self.kind == FieldType::Text && self.details.format == format
    }
}
