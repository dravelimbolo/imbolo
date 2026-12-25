//! Champs d'une ressource, écrits `nom:type` ou `nom:type?`.

use std::str::FromStr;

use super::{Target, is_identifier};

/// Type d'un champ.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldType {
    /// Texte de 255 caractères au plus.
    Text,
    /// Entier signé de 64 bits.
    Integer,
    /// Vrai ou faux.
    Boolean,
    /// Jour du calendrier, sans fuseau.
    Date,
    /// Moment précis, enregistré en UTC.
    Instant,
    /// Lien vers un élément d'une autre ressource du module.
    Link,
}

impl FieldType {
    /// Indique si l'affichage dépend du fuseau ou de l'ordre du jour et du mois.
    pub(super) const fn is_time(self) -> bool {
        matches!(self, Self::Date | Self::Instant)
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
        let (kind, optional) = match kind.strip_suffix('?') {
            Some(kind) => (kind, true),
            None => (kind, false),
        };
        if kind.starts_with(|first: char| first.is_ascii_uppercase()) {
            return Self::link(name, kind, optional);
        }
        let kind = match kind {
            "text" => FieldType::Text,
            "int" => FieldType::Integer,
            "bool" => FieldType::Boolean,
            "date" => FieldType::Date,
            "datetime" => FieldType::Instant,
            _ => {
                return Err(format!(
                    "type « {kind} » inconnu : text, int, bool, date, datetime, file? ou le nom d'une ressource comme Categorie, suivi de ? si facultatif"
                ));
            }
        };
        Ok(Self {
            name: name.to_owned(),
            kind,
            optional,
            target: None,
            label: None,
        })
    }
}

impl Field {
    /// Lien nommé `categorie`, enregistré dans `categorie_id`.
    pub(super) fn link(name: &str, target: &str, optional: bool) -> Result<Self, String> {
        let column = format!("{name}_id");
        let is_name = target.chars().all(|c| c.is_ascii_alphanumeric());
        if !is_identifier(&column) || !is_name {
            return Err(format!("lien « {name}:{target} » invalide ou trop long"));
        }
        Ok(Self {
            name: column,
            kind: FieldType::Link,
            optional,
            target: Some(Target::named(target)),
            label: None,
        })
    }

    /// Nom sans le suffixe d'un lien : `categorie` pour `categorie_id`.
    pub(super) fn base(&self) -> &str {
        let link = self.target.as_ref();
        link.and_then(|_| self.name.strip_suffix("_id"))
            .unwrap_or(&self.name)
    }

    /// Libellé affiché.
    pub(super) fn label(&self) -> String {
        let default = || super::pages::label(self.base());
        self.label.clone().unwrap_or_else(default)
    }

    pub(super) fn rust_type(&self) -> String {
        let name = match self.kind {
            FieldType::Text => "String",
            FieldType::Integer | FieldType::Link => "i64",
            FieldType::Boolean => "bool",
            FieldType::Date => "imbolo_runtime::time::Date",
            FieldType::Instant => "imbolo_runtime::time::Instant",
        };
        self.wrapped(name)
    }

    /// Décrit une date comme un texte dans la documentation de l'API.
    ///
    /// Avec `inline`, un commentaire sur le champ en ferait aussi un objet.
    pub(super) fn schema(&self) -> String {
        let (format, example) = match self.kind {
            FieldType::Date => ("Date", "2026-07-14"),
            FieldType::Instant => ("DateTime", "2026-07-14T07:30:00Z"),
            _ => return String::new(),
        };
        let name = self.wrapped("String");
        format!("#[schema(value_type = {name}, format = {format}, examples(\"{example}\"))]\n")
    }

    /// Type de la colonne, dans le stockage.
    pub(super) fn row_type(&self) -> String {
        match self.kind {
            FieldType::Date => self.wrapped("imbolo_data::time::DateColumn"),
            FieldType::Instant => self.wrapped("imbolo_data::time::InstantColumn"),
            _ => self.rust_type(),
        }
    }

    fn wrapped(&self, name: &str) -> String {
        if self.optional {
            format!("Option<{name}>")
        } else {
            name.to_owned()
        }
    }

    /// Passage entre le métier et le stockage, dans un sens ou dans l'autre.
    pub(super) const fn conversion(&self) -> &'static str {
        match (self.kind.is_time(), self.optional) {
            (false, _) => "",
            (true, false) => ".into()",
            (true, true) => ".map(Into::into)",
        }
    }

    /// Colonne de migration, avec les fonctions de SeaORM.
    pub(super) fn column(&self) -> String {
        let function = match self.kind {
            FieldType::Text => "string",
            FieldType::Integer | FieldType::Link => "big_integer",
            FieldType::Boolean => "boolean",
            FieldType::Date => "date",
            FieldType::Instant => "date_time",
        };
        let suffix = if self.optional { "_null" } else { "" };
        format!("schema::{function}{suffix}(\"{}\")", self.name)
    }

    /// Valeur d'exemple, en Rust.
    pub(super) fn rust_sample(&self) -> String {
        let value = match self.kind {
            FieldType::Text => "\"Exemple\".to_owned()",
            FieldType::Integer | FieldType::Link => "42",
            FieldType::Boolean => "true",
            FieldType::Date => "\"2026-07-14\".parse().unwrap()",
            FieldType::Instant => "\"2026-07-14T07:30:00Z\".parse().unwrap()",
        };
        if self.optional {
            format!("Some({value})")
        } else {
            value.to_owned()
        }
    }

    /// Valeur d'exemple, en JSON.
    pub(super) fn json_sample(&self) -> &'static str {
        match self.kind {
            FieldType::Text => "\"Exemple\"",
            FieldType::Integer | FieldType::Link => "42",
            FieldType::Boolean => "true",
            FieldType::Date => "\"2026-07-14\"",
            FieldType::Instant => "\"2026-07-14T07:30:00Z\"",
        }
    }

    /// Valeur d'exemple, telle qu'un navigateur l'envoie.
    pub(super) fn form_sample(&self) -> &'static str {
        match (self.kind, self.optional) {
            (FieldType::Text, _) => "Exemple",
            (FieldType::Integer | FieldType::Link, _) => "42",
            (FieldType::Boolean, false) => "on",
            (FieldType::Boolean, true) => "true",
            (FieldType::Date, _) => "2026-07-14",
            (FieldType::Instant, _) => "2026-07-14T09:30",
        }
    }
}
