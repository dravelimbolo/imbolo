//! Valeurs d'exemple d'un champ : elles respectent sa forme et ses limites.

use super::{Field, FieldType, TextFormat};

const EXAMPLE: &str = "Exemple";
const NUMBER: i64 = 42;
/// `unique()` rend douze chiffres au plus.
const DIGITS: usize = 12;

impl Field {
    /// Texte d'exemple, à la bonne longueur.
    fn text_sample(&self) -> String {
        match self.details.format {
            TextFormat::Plain | TextFormat::Long => {
                let maximum = usize::try_from(self.details.length()).unwrap_or(usize::MAX);
                let minimum = self.minimum_length();
                let letters = EXAMPLE.chars().cycle();
                letters
                    .take(minimum.max(EXAMPLE.len()).min(maximum))
                    .collect()
            }
            TextFormat::Slug => {
                let slug = "exemple".chars().cycle();
                let maximum = usize::try_from(self.details.length()).unwrap_or(usize::MAX);
                slug.take(self.minimum_length().max(EXAMPLE.len()).min(maximum))
                    .collect()
            }
            TextFormat::Email => "exemple@example.org".to_owned(),
            TextFormat::Url => "https://example.org/exemple".to_owned(),
            TextFormat::Phone => "+33123456789".to_owned(),
            TextFormat::Color => "#0f5c4a".to_owned(),
            TextFormat::Choice => self.details.choices[0].clone(),
        }
    }

    /// Un nombre unique, écrit sans guillemets en JSON.
    pub(super) fn is_unique_number(&self) -> bool {
        self.details.is_unique && self.kind == FieldType::Integer
    }

    fn minimum_length(&self) -> usize {
        usize::try_from(self.details.minimum.unwrap_or(1)).unwrap_or(1)
    }

    fn number_sample(&self) -> i64 {
        let (minimum, maximum) = (self.details.minimum, self.details.maximum);
        NUMBER
            .max(minimum.unwrap_or(i64::MIN))
            .min(maximum.unwrap_or(i64::MAX))
    }

    /// Nombre à virgule d'exemple, écrit comme l'API le rend.
    fn decimal_sample(&self) -> String {
        let (whole, scale) = (self.number_sample(), self.details.scale() as usize);
        let first = if self.details.maximum == Some(whole) {
            0
        } else {
            5
        };
        format!("{whole}.{first:0<scale$}")
    }

    /// Valeur d'exemple, en Rust.
    pub(super) fn rust_sample(&self) -> String {
        let value = match self.kind {
            FieldType::Text => format!("\"{}\".to_owned()", self.text_sample()),
            FieldType::Integer | FieldType::Link => self.number_sample().to_string(),
            FieldType::Links => format!("vec![{}]", self.number_sample()),
            FieldType::Decimal => format!("\"{}\".parse().unwrap()", self.decimal_sample()),
            FieldType::Time => "\"09:30\".parse().unwrap()".to_owned(),
            FieldType::Boolean => "true".to_owned(),
            FieldType::Date => "\"2026-07-14\".parse().unwrap()".to_owned(),
            FieldType::Instant => "\"2026-07-14T07:30:00Z\".parse().unwrap()".to_owned(),
        };
        if self.optional {
            format!("Some({value})")
        } else {
            value
        }
    }

    /// Valeur d'exemple, en JSON.
    pub(super) fn json_sample(&self) -> String {
        match self.kind {
            FieldType::Text => format!("\"{}\"", self.text_sample()),
            FieldType::Integer | FieldType::Link => self.number_sample().to_string(),
            FieldType::Links => format!("[{}]", self.number_sample()),
            FieldType::Decimal => format!("\"{}\"", self.decimal_sample()),
            FieldType::Time => "\"09:30\"".to_owned(),
            FieldType::Boolean => "true".to_owned(),
            FieldType::Date => "\"2026-07-14\"".to_owned(),
            FieldType::Instant => "\"2026-07-14T07:30:00Z\"".to_owned(),
        }
    }

    /// Valeur d'exemple, telle qu'un navigateur l'envoie.
    pub(super) fn form_sample(&self) -> String {
        match (self.kind, self.optional) {
            (FieldType::Text, _) => self.text_sample(),
            (FieldType::Integer | FieldType::Link | FieldType::Links, _) => {
                self.number_sample().to_string()
            }
            (FieldType::Decimal, _) => self.decimal_sample(),
            (FieldType::Time, _) => "09:30".to_owned(),
            (FieldType::Boolean, false) => "on".to_owned(),
            (FieldType::Boolean, true) => "true".to_owned(),
            (FieldType::Date, _) => "2026-07-14".to_owned(),
            (FieldType::Instant, _) => "2026-07-14T09:30".to_owned(),
        }
    }

    /// Valeur différente à chaque appel, pour les tests qui partagent une base.
    ///
    /// Un lien n'en a pas besoin : chaque test crée l'élément qu'il vise.
    pub(super) fn unique_sample(&self) -> Option<String> {
        if !self.details.is_unique || self.target.is_some() {
            return None;
        }
        if self.kind == FieldType::Integer {
            let (minimum, maximum) = (self.details.minimum, self.details.maximum);
            let start = minimum.unwrap_or(0);
            let count = maximum.map(|maximum| maximum.saturating_sub(start).saturating_add(1));
            // Une seule valeur possible : elle ne peut pas changer.
            return Some(match (start, count) {
                (_, Some(1)) => start.to_string(),
                (0, None) => "unique()".to_owned(),
                (_, None) => format!("{start} + unique()"),
                (0, Some(count)) => format!("unique() % {count}"),
                (_, Some(count)) => format!("{start} + unique() % {count}"),
            });
        }
        Some(match self.details.format {
            TextFormat::Email => "format!(\"exemple-{}@example.org\", unique())".to_owned(),
            TextFormat::Url => "format!(\"https://example.org/exemple-{}\", unique())".to_owned(),
            TextFormat::Phone => "format!(\"+33{:012}\", unique())".to_owned(),
            TextFormat::Color => "format!(\"#{:06x}\", unique() % 0x0100_0000)".to_owned(),
            _ => self.unique_text(),
        })
    }

    fn unique_text(&self) -> String {
        let maximum = usize::try_from(self.details.length()).unwrap_or(usize::MAX);
        let minimum = self.minimum_length();
        let prefix = "exemple-";
        if maximum >= prefix.len() + DIGITS {
            let width = minimum.saturating_sub(prefix.len()).max(1);
            return format!("format!(\"{prefix}{{:0{width}}}\", unique())");
        }
        let width = maximum.min(minimum.max(DIGITS));
        if width >= DIGITS {
            format!("format!(\"{{:0{width}}}\", unique())")
        } else {
            let count = 10_u64.pow(u32::try_from(width).unwrap_or(1));
            format!("format!(\"{{:0{width}}}\", unique() % {count})")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn respecte_les_limites_du_champ() {
        for (field, sample) in [
            ("nom:text", "\"Exemple\""),
            ("nom:text,max=3", "\"Exe\""),
            ("nom:text,min=9", "\"ExempleEx\""),
            ("note:int,max=5", "5"),
            ("annee:int,min=1900", "1900"),
            ("prix:decimal", "\"42.50\""),
            ("prix:decimal,max=9,scale=3", "\"9.000\""),
            ("etat:choice=a/b", "\"a\""),
        ] {
            assert_eq!(field.parse::<Field>().unwrap().json_sample(), sample);
        }
        for (field, sample) in [
            ("isbn:text,max=13,unique", "format!(\"{:012}\", unique())"),
            (
                "code:text,max=4,unique",
                "format!(\"{:04}\", unique() % 10000)",
            ),
            ("numero:int,min=1,max=99,unique", "1 + unique() % 99"),
        ] {
            let field: Field = field.parse().unwrap();
            assert_eq!(field.unique_sample().as_deref(), Some(sample));
        }
    }
}
