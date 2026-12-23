//! Champs d'une ressource, écrits `nom:type` ou `nom:type?`.

use std::str::FromStr;

use super::is_identifier;

/// Type d'un champ.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldType {
    /// Texte de 255 caractères au plus.
    Text,
    /// Entier signé de 64 bits.
    Integer,
    /// Vrai ou faux.
    Boolean,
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
        let kind = match kind {
            "text" => FieldType::Text,
            "int" => FieldType::Integer,
            "bool" => FieldType::Boolean,
            _ => {
                return Err(format!(
                    "type « {kind} » inconnu : text, int ou bool, suivi de ? si facultatif"
                ));
            }
        };
        Ok(Self {
            name: name.to_owned(),
            kind,
            optional,
        })
    }
}

impl Field {
    pub(super) fn rust_type(&self) -> String {
        let name = match self.kind {
            FieldType::Text => "String",
            FieldType::Integer => "i64",
            FieldType::Boolean => "bool",
        };
        if self.optional {
            format!("Option<{name}>")
        } else {
            name.to_owned()
        }
    }

    /// Colonne de migration, avec les fonctions de SeaORM.
    pub(super) fn column(&self) -> String {
        let function = match self.kind {
            FieldType::Text => "string",
            FieldType::Integer => "big_integer",
            FieldType::Boolean => "boolean",
        };
        let suffix = if self.optional { "_null" } else { "" };
        format!("schema::{function}{suffix}(\"{}\")", self.name)
    }

    /// Valeur d'exemple, en Rust.
    pub(super) fn rust_sample(&self) -> String {
        let value = match self.kind {
            FieldType::Text => "\"Exemple\".to_owned()",
            FieldType::Integer => "42",
            FieldType::Boolean => "true",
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
            FieldType::Integer => "42",
            FieldType::Boolean => "true",
        }
    }

    /// Valeur d'exemple, telle qu'un navigateur l'envoie.
    pub(super) fn form_sample(&self) -> &'static str {
        match (self.kind, self.optional) {
            (FieldType::Text, _) => "Exemple",
            (FieldType::Integer, _) => "42",
            (FieldType::Boolean, false) => "on",
            (FieldType::Boolean, true) => "true",
        }
    }
}
