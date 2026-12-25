//! Présentations d'une valeur pour une personne : prix, grand nombre, date longue, extrait.
//!
//! La valeur enregistrée reste précise. Seul l'affichage change, avec la langue de la page.

use std::fmt::Display;

use super::Frame;
use crate::time::{Date, Instant};

/// Espace fine qui empêche de couper un nombre en fin de ligne.
const THIN_SPACE: char = '\u{202f}';
/// Espace qui garde le symbole avec son nombre.
const FIXED_SPACE: char = '\u{a0}';
/// La traduction de ces exemples donne les signes et l'ordre de la langue.
const DECIMAL: &str = "1,5";
const THOUSAND: &str = "1 000";
const PRICE: &str = "1 €";

const MONTHS: [&str; 12] = [
    "janvier",
    "février",
    "mars",
    "avril",
    "mai",
    "juin",
    "juillet",
    "août",
    "septembre",
    "octobre",
    "novembre",
    "décembre",
];

const MINUTE: u64 = 60;
const HOUR: u64 = 60 * MINUTE;
const DAY: u64 = 24 * HOUR;
const MONTH: u64 = 30 * DAY;
const YEAR: u64 = 365 * DAY;

impl Frame {
    /// Signe entre les unités et les décimales.
    pub(super) fn decimal_mark(&self) -> String {
        self.t(DECIMAL).chars().skip(1).take(1).collect()
    }

    /// Grand nombre facile à lire : `1234567.5` devient « 1 234 567,5 ».
    #[must_use]
    pub fn number(&self, number: impl Display) -> String {
        let text = number.to_string();
        let (sign, digits) = text
            .strip_prefix('-')
            .map_or(("", &*text), |rest| ("-", rest));
        let (whole, fraction) = digits.split_once('.').unwrap_or((digits, ""));
        let separator = match self.t(THOUSAND).chars().nth(1) {
            Some(' ') | None => THIN_SPACE,
            Some(separator) => separator,
        };
        let mut shown = sign.to_owned();
        for (position, digit) in whole.chars().enumerate() {
            if position > 0 && (whole.len() - position).is_multiple_of(3) {
                shown.push(separator);
            }
            shown.push(digit);
        }
        if !fraction.is_empty() {
            shown.push_str(&self.decimal_mark());
            shown.push_str(fraction);
        }
        shown
    }

    /// Prix avec son symbole : `1250.00` et `€` donnent « 1 250,00 € ».
    #[must_use]
    pub fn money(&self, amount: impl Display, symbol: &str) -> String {
        let number = self.number(amount);
        if self.t(PRICE).starts_with('1') {
            return format!("{number}{FIXED_SPACE}{symbol}");
        }
        number.strip_prefix('-').map_or_else(
            || format!("{symbol}{number}"),
            |number| format!("-{symbol}{number}"),
        )
    }

    /// Date avec le nom du mois : « 4 juillet 2026 ».
    #[must_use]
    pub fn long_date(&self, date: &Date) -> String {
        let date = date.get();
        let day = match date.day() {
            1 => self.t("1er"),
            day => day.to_string(),
        };
        let month = usize::try_from(date.month() - 1).unwrap_or_default();
        format!("{day} {} {}", self.t(MONTHS[month]), date.year())
    }

    /// Temps écoulé ou restant : « il y a 3 jours », « dans 2 heures ».
    #[must_use]
    pub fn ago(&self, moment: &Instant) -> String {
        self.distance(*moment, Instant::now())
    }

    fn distance(&self, moment: Instant, now: Instant) -> String {
        let elapsed = now.seconds().saturating_sub(moment.seconds());
        let seconds = elapsed.unsigned_abs();
        let (unit, name) = match seconds {
            0..MINUTE => return self.t("à l'instant"),
            MINUTE..HOUR => (MINUTE, "minute"),
            HOUR..DAY => (HOUR, "heure"),
            DAY..MONTH => (DAY, "jour"),
            MONTH..YEAR => (MONTH, "mois"),
            YEAR.. => (YEAR, "an"),
        };
        let count = seconds / unit;
        let plural = if count > 1 && name != "mois" { "s" } else { "" };
        let before = if elapsed < 0 { "dans" } else { "il y a" };
        self.t(format!("{before} {count} {name}{plural}"))
    }

    /// Début d'un texte, coupé entre deux mots : « Une pirogue… ».
    ///
    /// Le résultat ne dépasse jamais `maximum` caractères, signe de coupure compris.
    #[must_use]
    pub fn excerpt(&self, text: &str, maximum: usize) -> String {
        let text = text.trim();
        if text.chars().count() <= maximum {
            return text.to_owned();
        }
        let room = maximum.saturating_sub(1);
        let end = |characters| {
            text.char_indices()
                .nth(characters)
                .map_or(0, |(end, _)| end)
        };
        let start = &text[..end(room)];
        // La coupure tombe déjà entre deux mots si le caractère suivant est une espace.
        let is_between = text[start.len()..].starts_with(char::is_whitespace);
        let words = if is_between {
            start
        } else {
            // Un premier mot trop long est coupé : mieux vaut un morceau que rien.
            start
                .rfind(char::is_whitespace)
                .map_or(start, |end| &start[..end])
        };
        let words = words.trim_end_matches(|c: char| c.is_whitespace() || ",;:".contains(c));
        format!("{words}…")
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;
    use crate::language::Languages;

    fn frame(code: &str) -> Frame {
        let languages = Languages::new(&["fr", "en"]).unwrap();
        Frame {
            language: Some(languages.choose(Some(code), None)),
            ..Frame::default()
        }
    }

    #[test]
    fn separe_les_milliers() {
        for (number, french, english) in [
            ("0", "0", "0"),
            ("999", "999", "999"),
            ("-1000", "-1\u{202f}000", "-1,000"),
            ("1234567.50", "1\u{202f}234\u{202f}567,50", "1,234,567.50"),
        ] {
            assert_eq!(frame("fr").number(number), french);
            assert_eq!(Frame::default().number(number), french);
            assert_eq!(frame("en").number(number), english);
        }
    }

    #[test]
    fn place_le_symbole_selon_la_langue() {
        assert_eq!(frame("fr").money("1250.00", "€"), "1\u{202f}250,00\u{a0}€");
        assert_eq!(frame("en").money("1250.00", "€"), "€1,250.00");
        assert_eq!(frame("en").money("-5.00", "$"), "-$5.00");
    }

    #[test]
    fn ecrit_le_mois_en_toutes_lettres() {
        let shown = |code, date: &str| frame(code).long_date(&date.parse().unwrap());
        assert_eq!(shown("fr", "2026-07-04"), "4 juillet 2026");
        assert_eq!(shown("fr", "2026-08-01"), "1er août 2026");
        assert_eq!(shown("en", "2026-08-01"), "1 August 2026");
        assert_eq!(shown("en", "2026-12-31"), "31 December 2026");
    }

    #[test]
    fn dit_combien_de_temps_separe_deux_moments() {
        let now: Instant = "2026-07-04T12:00:00Z".parse().unwrap();
        for (moment, french, english) in [
            ("2026-07-04T11:59:30Z", "à l'instant", "just now"),
            ("2026-07-04T11:59:00Z", "il y a 1 minute", "1 minute ago"),
            ("2026-07-04T09:00:00Z", "il y a 3 heures", "3 hours ago"),
            ("2026-07-05T13:00:00Z", "dans 1 jour", "in 1 day"),
            ("2026-06-01T12:00:00Z", "il y a 1 mois", "1 month ago"),
            ("2026-01-01T12:00:00Z", "il y a 6 mois", "6 months ago"),
            ("2029-07-05T12:00:00Z", "dans 3 ans", "in 3 years"),
        ] {
            let moment = moment.parse().unwrap();
            assert_eq!(frame("fr").distance(moment, now), french);
            assert_eq!(frame("en").distance(moment, now), english);
        }
    }

    #[test]
    fn coupe_entre_deux_mots() {
        let frame = Frame::default();
        for (text, maximum, expected) in [
            ("Une pirogue part.", 17, "Une pirogue part."),
            ("Une pirogue part.", 14, "Une pirogue…"),
            ("Une pirogue part.", 12, "Une pirogue…"),
            ("Une pirogue, puis deux.", 14, "Une pirogue…"),
            ("Été éternel", 5, "Été…"),
            ("anticonstitutionnellement", 6, "antic…"),
            ("  ", 3, ""),
            ("abc", 0, "…"),
        ] {
            assert_eq!(frame.excerpt(text, maximum), expected, "{text} {maximum}");
        }
    }
}
