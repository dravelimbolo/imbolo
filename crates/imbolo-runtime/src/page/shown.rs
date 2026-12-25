//! Valeurs affichées dans la langue et le fuseau de la page.

use jiff::fmt::strtime::BrokenDownTime;

use super::Frame;
use crate::decimal::Decimal;
use crate::time::{Date, Instant, Time};

/// Ordre du jour et du mois, traduit comme une phrase.
const DATE: &str = "%d/%m/%Y";
const MOMENT: &str = "%d/%m/%Y %H:%M";

/// Valeur qu'une page peut montrer.
pub trait Shown {
    /// Texte affiché.
    fn shown(&self, frame: &Frame) -> String;
}

/// Une traduction mal écrite ne doit pas empêcher la page de s'afficher.
fn format(time: &BrokenDownTime, format: &str, frame: &Frame) -> String {
    let translated = time.to_string(frame.t(format));
    translated
        .or_else(|_| time.to_string(format))
        .unwrap_or_default()
}

impl Shown for Date {
    fn shown(&self, frame: &Frame) -> String {
        format(&self.get().into(), DATE, frame)
    }
}

impl Shown for Instant {
    fn shown(&self, frame: &Frame) -> String {
        format(
            &BrokenDownTime::from(&frame.zone.local(*self)),
            MOMENT,
            frame,
        )
    }
}

impl Shown for Time {
    fn shown(&self, _: &Frame) -> String {
        self.to_string()
    }
}

/// La traduction de cet exemple donne le signe décimal de la langue.
const DECIMAL: &str = "1,5";

impl<const SCALE: u32> Shown for Decimal<SCALE> {
    fn shown(&self, frame: &Frame) -> String {
        let mark = frame.t(DECIMAL).chars().nth(1).unwrap_or(',');
        self.to_string().replace('.', &mark.to_string())
    }
}

impl Shown for bool {
    fn shown(&self, frame: &Frame) -> String {
        frame.t(if *self { "Oui" } else { "Non" })
    }
}

impl Shown for i64 {
    fn shown(&self, _: &Frame) -> String {
        self.to_string()
    }
}

impl Shown for str {
    fn shown(&self, _: &Frame) -> String {
        self.to_owned()
    }
}

impl Shown for String {
    fn shown(&self, _: &Frame) -> String {
        self.clone()
    }
}

impl<T: Shown> Shown for Option<T> {
    fn shown(&self, frame: &Frame) -> String {
        let value = self.as_ref();
        value.map_or_else(|| frame.t("Non renseigné"), |value| value.shown(frame))
    }
}

/// Noms des éléments liés, séparés par une virgule.
impl Shown for Vec<String> {
    fn shown(&self, frame: &Frame) -> String {
        if self.is_empty() {
            return frame.t("Aucun");
        }
        self.join(", ")
    }
}

impl<T: Shown + ?Sized> Shown for &T {
    fn shown(&self, frame: &Frame) -> String {
        (**self).shown(frame)
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;
    use crate::language::Languages;
    use crate::time::Zone;

    fn frame(code: &str) -> Frame {
        let languages = Languages::new(&["fr", "en"]).unwrap();
        Frame {
            zone: Zone::named("Europe/Paris").unwrap(),
            language: Some(languages.choose(Some(code), None)),
            ..Frame::default()
        }
    }

    #[test]
    fn suit_la_langue_et_le_fuseau() {
        let day: Date = "2026-07-04".parse().unwrap();
        let moment: Instant = "2026-07-04T07:30:00Z".parse().unwrap();
        for (code, date, time, yes, none) in [
            (
                "fr",
                "04/07/2026",
                "04/07/2026 09:30",
                "Oui",
                "Non renseigné",
            ),
            (
                "en",
                "2026-07-04",
                "2026-07-04 09:30",
                "Yes",
                "Not provided",
            ),
        ] {
            let frame = frame(code);
            assert_eq!(frame.shown(day), date);
            assert_eq!(frame.shown(Some(moment)), time);
            assert_eq!(frame.shown(true), yes);
            assert_eq!(frame.shown(None::<bool>), none);
            // Une donnée n'est jamais traduite, même si elle ressemble à un texte de la page.
            assert_eq!(frame.shown("Oui".to_owned()), "Oui");
            assert_eq!(
                frame.shown(vec!["Oui".to_owned(), "Non".to_owned()]),
                "Oui, Non"
            );
        }
        assert_eq!(Frame::default().shown(day), "04/07/2026");
    }

    #[test]
    fn accorde_selon_la_langue() {
        let count = |code, number| frame(code).count(&number, "élément", "éléments");
        assert_eq!(
            [0, 1, 2].map(|n| count("fr", n)),
            ["élément", "élément", "éléments"]
        );
        assert_eq!(
            [0, 1, 2].map(|n| count("en", n)),
            ["items", "item", "items"]
        );
    }
}
