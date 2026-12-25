//! Règles écrites dans le métier et dans la documentation de l'API.

use std::fmt::Write as _;

use super::{Field, FieldType, TextFormat};

/// Début du commentaire qui garde le type et les attributs. Un client ajouté plus tard le relit.
pub(super) use imbolo_codegen::description::FIELD;

/// Contrôles de tous les champs, réunis dans une seule liste d'erreurs.
pub(super) fn validation(fields: &[Field]) -> String {
    let checks: String = fields.iter().filter_map(check).collect();
    if checks.is_empty() {
        return "Vec::new()\n".to_owned();
    }
    format!("let mut check = imbolo_runtime::rule::Check::new();\n{checks}check.errors()\n")
}

fn check(field: &Field) -> Option<String> {
    let (name, details) = (&field.name, &field.details);
    if field.is_many() {
        return Some(format!("check.links(\"{name}\", &self.{name});\n"));
    }
    let mut rules = String::new();
    match field.kind {
        FieldType::Text => {
            if !field.optional {
                rules.push_str(".required()");
            }
            if let Some(minimum) = details.minimum {
                let _ = write!(rules, ".minimum({minimum})");
            }
            let format = match details.format {
                TextFormat::Plain | TextFormat::Long => "",
                TextFormat::Email => ".email()",
                TextFormat::Url => ".url()",
                TextFormat::Phone => ".phone()",
                TextFormat::Color => ".color()",
                TextFormat::Slug => ".slug()",
                TextFormat::Choice => &format!(".one_of(&{})", constant(field)),
            };
            // La couleur et le choix ont déjà une longueur fixe.
            if !matches!(details.format, TextFormat::Color | TextFormat::Choice) {
                let _ = write!(rules, ".maximum({})", grouped(details.length()));
            }
            rules.push_str(format);
        }
        FieldType::Integer | FieldType::Decimal => {
            if let Some(minimum) = details.minimum {
                let _ = write!(rules, ".minimum({})", grouped(minimum));
            }
            if let Some(maximum) = details.maximum {
                let _ = write!(rules, ".maximum({})", grouped(maximum));
            }
        }
        _ => {}
    }
    if rules.is_empty() {
        return None;
    }
    let (function, value) = match (field.kind, field.optional) {
        (FieldType::Text, false) => ("text", ".as_str()"),
        (FieldType::Text, true) => ("text", ".as_deref()"),
        (FieldType::Decimal, _) => ("decimal", ""),
        _ => ("number", ""),
    };
    Some(format!(
        "check.{function}(\"{name}\", self.{name}{value}){rules};\n"
    ))
}

/// `10000` devient `10_000`, comme Clippy le demande.
fn grouped(number: i64) -> String {
    let digits = number.unsigned_abs().to_string();
    let sign = if number < 0 { "-" } else { "" };
    if digits.len() < 5 {
        return format!("{sign}{digits}");
    }
    let mut text = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            text.push('_');
        }
        text.push(digit);
    }
    sign.to_owned() + &text
}

fn constant(field: &Field) -> String {
    format!("{}_CHOICES", field.name.to_ascii_uppercase())
}

/// Constantes des choix, dans le métier.
pub(super) fn choices(fields: &[Field]) -> String {
    let fields = fields
        .iter()
        .filter(|field| field.is_format(TextFormat::Choice));
    let lines = fields.map(|field| {
        let choices = &field.details.choices;
        format!(
            "\n/// Valeurs possibles de `{}`.\npub const {}: [&str; {}] = {};\n",
            field.name,
            constant(field),
            choices.len(),
            list(choices, '"')
        )
    });
    lines.collect()
}

/// Liste de textes, entre `"` ou `'`.
pub(super) fn list(choices: &[String], quote: char) -> String {
    let choices = choices
        .iter()
        .map(|choice| format!("{quote}{choice}{quote}"));
    format!("[{}]", choices.collect::<Vec<_>>().join(", "))
}

impl Field {
    /// Description du champ dans la documentation de l'API.
    ///
    /// Une date y est un texte : avec `inline`, un commentaire sur le champ en ferait aussi un objet.
    pub(super) fn schema(&self) -> String {
        let mut parts = Vec::new();
        let details = &self.details;
        let date = match self.kind {
            FieldType::Date => Some(("Date", "2026-07-14")),
            FieldType::Instant => Some(("DateTime", "2026-07-14T07:30:00Z")),
            _ => None,
        };
        let exact = match self.kind {
            FieldType::Decimal => {
                let digits = format!("[.][0-9]{{1,{}}}", details.scale());
                Some((format!("^-?[0-9]+({digits})?$"), self.json_sample()))
            }
            FieldType::Time => Some((
                "^[0-9]{2}:[0-9]{2}(:[0-9]{2})?$".to_owned(),
                self.json_sample(),
            )),
            _ => None,
        };
        if let Some((pattern, example)) = exact {
            let name = self.wrapped("String");
            parts.push(format!(
                "value_type = {name}, pattern = \"{pattern}\", examples({example})"
            ));
        }
        if let Some((format, example)) = date {
            let name = self.wrapped("String");
            parts.push(format!(
                "value_type = {name}, format = {format}, examples(\"{example}\")"
            ));
        }
        if self.kind == FieldType::Text && self.specification().is_some() {
            match details.format {
                TextFormat::Email => parts.push("format = Email".to_owned()),
                TextFormat::Url => parts.push("format = \"uri\"".to_owned()),
                TextFormat::Choice => {
                    parts.push(format!("pattern = \"^({})$\"", details.choices.join("|")));
                }
                _ => {}
            }
            parts.extend(details.minimum.map(|n| format!("min_length = {n}")));
            if details.format != TextFormat::Choice {
                parts.push(format!("max_length = {}", grouped(details.length())));
            }
        }
        if self.is_many() {
            parts.push("max_items = 500".to_owned());
        }
        if self.kind == FieldType::Integer {
            parts.extend(details.minimum.map(|n| format!("minimum = {}", grouped(n))));
            parts.extend(details.maximum.map(|n| format!("maximum = {}", grouped(n))));
        }
        let comment = self
            .specification()
            .filter(|_| self.target.is_none() || details.is_unique);
        let comment = comment.map_or_else(String::new, |text| format!("/// {FIELD}{text}.\n"));
        if parts.is_empty() {
            comment
        } else {
            format!("{comment}#[schema({})]\n", parts.join(", "))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ecrit_une_ligne_par_champ() {
        let fields = ["nom:text", "bio:longtext?", "note:int,min=1", "actif:bool"];
        let fields: Vec<Field> = fields.map(|text| text.parse().unwrap()).into();
        let lines = validation(&fields);
        assert_eq!(lines.lines().count(), 5, "{lines}");
        assert!(lines.contains(".text(\"bio\", self.bio.as_deref()).maximum(10_000);"));
        assert_eq!(validation(&fields[3..]), "Vec::new()\n");
    }
}
