//! Lecture et contrôle des attributs d'un champ, comme `unique` ou `max=80`.

use super::{Details, Field, FieldType, TextFormat};

impl Field {
    /// Applique un attribut, comme `unique` ou `max=80`.
    pub(super) fn set(&mut self, attribute: &str) -> Result<(), String> {
        let (name, value) = match attribute.split_once('=') {
            Some((name, value)) => (name, Some(value)),
            None => (attribute, None),
        };
        let details = &mut self.details;
        let is_repeated = match (name, value) {
            ("unique", None) => std::mem::replace(&mut details.is_unique, true),
            ("index", None) => std::mem::replace(&mut details.is_indexed, true),
            ("min", Some(value)) => details.minimum.replace(number(name, value)?).is_some(),
            ("max", Some(value)) => details.maximum.replace(number(name, value)?).is_some(),
            ("scale", Some(value)) => details.scale.replace(scale(value)?).is_some(),
            ("default", Some(value)) => details.default.replace(value.to_owned()).is_some(),
            _ => {
                return Err(format!(
                    "attribut « {attribute} » du champ « {} » inconnu : unique, index, min=1, max=80, scale=3 ou default=valeur, et many juste après le nom d'une ressource",
                    self.name
                ));
            }
        };
        if is_repeated {
            return Err(self.refusal(&format!("« {name} » est répété")));
        }
        Ok(())
    }

    fn refusal(&self, reason: &str) -> String {
        format!("champ « {} » : {reason}", self.name)
    }

    /// Refuse un attribut qui n'a pas de sens pour ce type.
    pub(super) fn validate(&self) -> Result<(), String> {
        let refuse = |reason: &str| Err(self.refusal(reason));
        let details = &self.details;
        if self.is_many() && *details != Details::default() {
            return refuse("une liste de liens n'a pas d'autre attribut que many");
        }
        let (is_text, format) = (self.kind == FieldType::Text, details.format);
        let is_limited = details.minimum.is_some() || details.maximum.is_some();
        let is_number = matches!(self.kind, FieldType::Integer | FieldType::Decimal);
        let has_limits = is_number || is_text && format.has_free_length();
        if is_limited && !has_limits {
            return refuse("min et max concernent les nombres et la longueur des textes");
        }
        if details.scale.is_some() && self.kind != FieldType::Decimal {
            return refuse("scale concerne un nombre decimal");
        }
        let limits = [details.minimum, details.maximum];
        let is_large = |limit: i64| i32::try_from(limit).is_err();
        if self.kind == FieldType::Decimal && limits.into_iter().flatten().any(is_large) {
            return refuse("min et max sont trop grands");
        }
        if is_text {
            let longest = format.lengths().1;
            let lengths = [details.minimum, details.maximum];
            if lengths.into_iter().flatten().any(|n| n < 1 || n > longest) {
                return refuse(&format!("la longueur va de 1 à {longest}"));
            }
        }
        let maximum = if is_text {
            Some(details.length())
        } else {
            details.maximum
        };
        if maximum.is_some_and(|maximum| details.minimum.is_some_and(|minimum| minimum > maximum)) {
            return refuse("min est plus grand que max");
        }
        let can_be_unique = match self.kind {
            FieldType::Text => !matches!(format, TextFormat::Long | TextFormat::Choice),
            FieldType::Integer | FieldType::Link => true,
            FieldType::Decimal
            | FieldType::Boolean
            | FieldType::Date
            | FieldType::Time
            | FieldType::Instant
            | FieldType::Links => false,
        };
        if details.is_unique && !can_be_unique {
            return refuse("unique concerne les textes courts, les nombres et les liens");
        }
        if details.is_indexed && (details.is_unique || self.kind == FieldType::Link) {
            return refuse("la base a déjà un index pour ce champ");
        }
        if details.is_indexed && is_text && format == TextFormat::Long {
            return refuse("un long texte ne peut pas avoir d'index");
        }
        self.validate_default()
    }

    fn validate_default(&self) -> Result<(), String> {
        let Some(value) = &self.details.default else {
            return Ok(());
        };
        let refuse = |reason: &str| Err(self.refusal(reason));
        if self.optional || self.details.is_unique {
            return refuse("default concerne un champ obligatoire qui peut se répéter");
        }
        // Ce texte est recopié dans le code des pages et des écrans.
        let is_plain = |c: char| c.is_alphanumeric() || " .-_@:/+#".contains(c);
        let is_valid = match self.kind {
            FieldType::Integer => value.parse::<i64>().is_ok_and(|value| {
                let details = &self.details;
                details.minimum.is_none_or(|minimum| value >= minimum)
                    && details.maximum.is_none_or(|maximum| value <= maximum)
            }),
            FieldType::Decimal => self.accepts_decimal(value),
            FieldType::Time => is_time(value),
            FieldType::Boolean => ["true", "false"].contains(&value.as_str()),
            FieldType::Text if self.details.format == TextFormat::Choice => {
                self.details.choices.contains(value)
            }
            FieldType::Text => {
                let length = i64::try_from(value.chars().count()).unwrap_or(i64::MAX);
                let minimum = self.details.minimum.unwrap_or(1);
                !value.trim().is_empty()
                    && (minimum..=self.details.length()).contains(&length)
                    && value.chars().all(is_plain)
            }
            FieldType::Date | FieldType::Instant | FieldType::Link | FieldType::Links => {
                return refuse("ce type n'a pas de valeur default");
            }
        };
        if is_valid {
            Ok(())
        } else {
            refuse(&format!("la valeur default={value} ne convient pas"))
        }
    }

    fn accepts_decimal(&self, value: &str) -> bool {
        let details = &self.details;
        let (whole, fraction) = value.split_once('.').unwrap_or((value, "0"));
        let is_plain = !fraction.is_empty() && fraction.bytes().all(|c| c.is_ascii_digit());
        let is_precise = u32::try_from(fraction.len()).is_ok_and(|size| size <= details.scale());
        let digits = whole.strip_prefix('-').unwrap_or(whole);
        let is_whole = !digits.is_empty() && digits.bytes().all(|c| c.is_ascii_digit());
        // Comparé comme un nombre flottant : les limites sont entières et petites.
        let is_within = value.parse::<f64>().is_ok_and(|value| {
            let limit = |limit: i64| i32::try_from(limit).map_or(f64::MAX, f64::from);
            details
                .minimum
                .is_none_or(|minimum| value >= limit(minimum))
                && details
                    .maximum
                    .is_none_or(|maximum| value <= limit(maximum))
        });
        is_plain && is_precise && is_whole && digits.len() <= 9 && is_within
    }
}

fn scale(value: &str) -> Result<u32, String> {
    let scale = value.parse().ok().filter(|scale| (1..=6).contains(scale));
    scale.ok_or_else(|| format!("attribut scale={value} : écrire un nombre de 1 à 6"))
}

fn is_time(value: &str) -> bool {
    let two = |text: &str, limit: u8| {
        text.len() == 2 && text.parse::<u8>().is_ok_and(|number| number < limit)
    };
    let parts = value.split_once(':');
    parts.is_some_and(|(hour, minute)| two(hour, 24) && two(minute, 60))
}

fn number(name: &str, value: &str) -> Result<i64, String> {
    let number = value.parse();
    number.map_err(|_| format!("attribut {name}={value} : écrire un nombre entier"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ecrit_un_champ_comme_il_est_lu() {
        for text in [
            "nom:text,max=80",
            "bio:longtext?",
            "courriel:email,unique",
            "note:int,min=1,max=5,default=3",
            "statut:choice=en_attente/payee,default=payee,index",
            "actif:bool,default=true",
            "sortie:date,index",
            "prix:decimal,min=0,max=1000,default=9.90",
            "poids:decimal?,scale=3",
            "ouverture:time,default=08:30",
        ] {
            let field: Field = text.parse().unwrap();
            let written = field.specification().unwrap();
            let suffix = if field.optional { "?" } else { "" };
            let (kind, rest) = written.split_once(',').unwrap_or((&written, ""));
            let comma = if rest.is_empty() { "" } else { "," };
            assert_eq!(format!("{}:{kind}{suffix}{comma}{rest}", field.name), text);
        }
        for text in ["nom:text", "prix:decimal?", "fin:datetime", "depart:time"] {
            assert_eq!(
                text.parse::<Field>().unwrap().specification(),
                None,
                "{text}"
            );
        }
    }

    #[test]
    fn refuse_un_attribut_sans_sens() {
        for text in [
            "nom:text,max=300",
            "nom:text,max=0",
            "nom:text,min=9,max=3",
            "nom:text,max=a",
            "nom:text,taille=3",
            "nom:text,unique,unique",
            "nom:text?,default=a",
            "nom:text,default=a\"b",
            "nom:text=a",
            "bio:longtext,unique",
            "actif:bool,unique",
            "actif:bool,default=oui",
            "sortie:date,min=3",
            "note:int,max=5,default=6",
            "prix:decimal,scale=7",
            "prix:decimal,unique",
            "prix:decimal,default=1.234",
            "prix:decimal,default=-1,min=0",
            "prix:int,scale=2",
            "depart:time,default=25:00",
            "statut:choice",
            "statut:choice=seul",
            "statut:choice=a/a",
            "statut:choice=A/b",
            "statut:choice=a/b,default=c",
            "auteur:Auteur,index",
            "auteur:Auteur,default=1",
            "auteurs:Auteur?,many",
            "auteurs:Auteur,many,unique",
            "auteurs:Auteur,unique,many",
            "nom:text,many",
        ] {
            assert!(text.parse::<Field>().is_err(), "{text}");
        }
    }
}
