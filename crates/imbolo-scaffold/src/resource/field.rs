//! Champs d'une ressource, écrits `nom:type`, `nom:type?` ou `nom:type,attribut`.

use std::str::FromStr;

use super::details::Details;
use super::{Target, is_identifier};

/// Attribut qui suit le nom d'une ressource pour lier plusieurs éléments.
const MANY: &str = "many";

/// Type d'un champ.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldType {
    /// Texte, dont la forme est donnée par [`Details::format`].
    Text,
    /// Entier signé de 64 bits.
    Integer,
    /// Nombre à virgule exact.
    Decimal,
    /// Vrai ou faux.
    Boolean,
    /// Jour du calendrier, sans fuseau.
    Date,
    /// Heure d'une journée, sans date ni fuseau.
    Time,
    /// Moment précis, enregistré en UTC.
    Instant,
    /// Lien vers un élément d'une autre ressource du module.
    Link,
    /// Liens vers plusieurs éléments d'une autre ressource du module.
    Links,
}

impl FieldType {
    /// Indique si le type vient d'Imbolo, avec sa propre colonne.
    pub(super) const fn is_provided(self) -> bool {
        matches!(
            self,
            Self::Decimal | Self::Date | Self::Time | Self::Instant
        )
    }
}

/// Champ d'une ressource.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Field {
    /// Nom, en minuscules.
    pub name: String,
    /// Type.
    pub kind: FieldType,
    /// Vrai si la valeur peut manquer.
    pub optional: bool,
    /// Ressource visée par un lien.
    pub target: Option<Target>,
    /// Libellé choisi. Sans lui, le nom sert de libellé.
    pub label: Option<String>,
    /// Forme d'un texte et attributs.
    pub details: Details,
}

impl FromStr for Field {
    type Err = String;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let (name, kind) = text
            .split_once(':')
            .ok_or_else(|| format!("champ « {text} » : écrire nom:type, par exemple prix:int"))?;
        if !is_identifier(name) || name == "id" {
            return Err(format!("nom de champ « {name} » invalide ou réservé"));
        }
        let mut parts = kind.split(',').peekable();
        let kind = parts.next().unwrap_or_default();
        let (kind, optional) = match kind.strip_suffix('?') {
            Some(kind) => (kind, true),
            None => (kind, false),
        };
        let mut field = if kind.starts_with(|first: char| first.is_ascii_uppercase()) {
            if parts.next_if_eq(&MANY).is_some() {
                if optional {
                    return Err(format!(
                        "champ « {name} » : une liste de liens peut déjà être vide, retirer ?"
                    ));
                }
                Self::links(name, kind)?
            } else {
                Self::link(name, kind, optional)?
            }
        } else {
            Self::simple(name, kind, optional)?
        };
        for attribute in parts {
            field.set(attribute)?;
        }
        field.validate()?;
        Ok(field)
    }
}

impl Field {
    fn simple(name: &str, kind: &str, optional: bool) -> Result<Self, String> {
        let (kind, details) = match kind {
            "int" => (FieldType::Integer, Details::default()),
            "decimal" => (FieldType::Decimal, Details::default()),
            "bool" => (FieldType::Boolean, Details::default()),
            "date" => (FieldType::Date, Details::default()),
            "time" => (FieldType::Time, Details::default()),
            "datetime" => (FieldType::Instant, Details::default()),
            _ => match Details::text(kind) {
                Some(details) => (FieldType::Text, details?),
                None => {
                    return Err(format!(
                        "type « {kind} » inconnu : text, longtext, email, url, phone, color, slug, choice=a/b, int, decimal, bool, date, time, datetime, file? ou le nom d'une ressource comme Categorie, suivi de ? si facultatif"
                    ));
                }
            },
        };
        Ok(Self {
            name: name.to_owned(),
            kind,
            optional,
            target: None,
            label: None,
            details,
        })
    }

    /// Lien nommé `categorie`, enregistré dans `categorie_id`.
    pub(super) fn link(name: &str, target: &str, optional: bool) -> Result<Self, String> {
        Self::linked(name, target, FieldType::Link, optional)
    }

    /// Liens nommés `etiquettes`, donnés par `etiquettes_ids`.
    pub(super) fn links(name: &str, target: &str) -> Result<Self, String> {
        Self::linked(name, target, FieldType::Links, false)
    }

    fn linked(name: &str, target: &str, kind: FieldType, optional: bool) -> Result<Self, String> {
        let suffix = if kind == FieldType::Links {
            "_ids"
        } else {
            "_id"
        };
        let column = format!("{name}{suffix}");
        let is_name = target.chars().all(|c| c.is_ascii_alphanumeric());
        if !is_identifier(&column) || !is_name {
            return Err(format!("lien « {name}:{target} » invalide ou trop long"));
        }
        Ok(Self {
            name: column,
            kind,
            optional,
            target: Some(Target::named(target)),
            label: None,
            details: Details::default(),
        })
    }

    /// Vrai pour plusieurs liens, gardés dans leur propre table et non dans une colonne.
    pub(super) fn is_many(&self) -> bool {
        self.kind == FieldType::Links
    }

    /// Nom sans le suffixe d'un lien : `categorie` pour `categorie_id`.
    pub(super) fn base(&self) -> &str {
        let link = self.target.as_ref();
        let suffix = if self.is_many() { "_ids" } else { "_id" };
        link.and_then(|_| self.name.strip_suffix(suffix))
            .unwrap_or(&self.name)
    }

    /// Libellé affiché.
    pub(super) fn label(&self) -> String {
        let default = || super::pages::label(self.base());
        self.label.clone().unwrap_or_else(default)
    }

    pub(super) fn rust_type(&self) -> String {
        let name = match self.kind {
            FieldType::Decimal => {
                let scale = self.details.scale();
                return self.wrapped(&format!("imbolo_runtime::decimal::Decimal<{scale}>"));
            }
            FieldType::Text => "String",
            FieldType::Integer | FieldType::Link => "i64",
            FieldType::Links => "Vec<i64>",
            FieldType::Boolean => "bool",
            FieldType::Date => "imbolo_runtime::time::Date",
            FieldType::Time => "imbolo_runtime::time::Time",
            FieldType::Instant => "imbolo_runtime::time::Instant",
        };
        self.wrapped(name)
    }

    /// Type de la colonne, dans le stockage.
    pub(super) fn row_type(&self) -> String {
        match self.kind {
            FieldType::Date => self.wrapped("imbolo_data::time::DateColumn"),
            FieldType::Decimal => {
                let scale = self.details.scale();
                self.wrapped(&format!("imbolo_data::decimal::DecimalColumn<{scale}>"))
            }
            FieldType::Time => self.wrapped("imbolo_data::time::TimeColumn"),
            FieldType::Instant => self.wrapped("imbolo_data::time::InstantColumn"),
            _ => self.rust_type(),
        }
    }

    pub(super) fn wrapped(&self, name: &str) -> String {
        if self.optional {
            format!("Option<{name}>")
        } else {
            name.to_owned()
        }
    }

    /// Passage entre le métier et le stockage, dans un sens ou dans l'autre.
    pub(super) const fn conversion(&self) -> &'static str {
        match (self.kind.is_provided(), self.optional) {
            (false, _) => "",
            (true, false) => ".into()",
            (true, true) => ".map(Into::into)",
        }
    }

    /// Colonne de migration, avec les fonctions de SeaORM.
    pub(super) fn column(&self) -> String {
        let (function, length) = match self.kind {
            FieldType::Text => self.details.column(),
            // Plusieurs liens n'ont pas de colonne : cette valeur n'est jamais écrite.
            FieldType::Integer | FieldType::Decimal | FieldType::Link | FieldType::Links => {
                ("big_integer", String::new())
            }
            FieldType::Boolean => ("boolean", String::new()),
            FieldType::Date => ("date", String::new()),
            FieldType::Time => ("time", String::new()),
            FieldType::Instant => ("date_time", String::new()),
        };
        let suffix = if self.optional { "_null" } else { "" };
        format!("schema::{function}{suffix}(\"{}\"{length})", self.name)
    }
}
