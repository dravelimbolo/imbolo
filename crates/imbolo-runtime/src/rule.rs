//! Règles d'un champ, écrites une fois dans le métier.
//!
//! La première règle refusée donne le message du champ. Une valeur absente est acceptée,
//! sauf avec [`Text::required`].
//!
//! ```
//! use imbolo_runtime::rule::Check;
//!
//! let (courriel, site, note) = ("aya", None, 7);
//! let mut check = Check::new();
//! check.text("courriel", courriel).required().maximum(254).email();
//! check.text("site", site).url();
//! check.number("note", note).minimum(1).maximum(5);
//! assert_eq!(check.errors(), [
//!     ("courriel", "écrire une adresse comme nom@example.org".to_owned()),
//!     ("note", "5 au maximum".to_owned()),
//! ]);
//! ```

use axum::http::Uri;

use crate::decimal::Decimal;

/// Nombre d'éléments qu'un seul peut lier, égal à celui des choix proposés.
const MAXIMUM_LINKS: usize = 500;

/// Erreurs trouvées dans les champs d'un contenu.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Check {
    errors: Vec<(&'static str, String)>,
}

impl Check {
    /// Aucune erreur au départ.
    #[must_use]
    pub const fn new() -> Self {
        Self { errors: Vec::new() }
    }

    /// Commence les règles d'un texte, obligatoire ou non.
    pub fn text<'a>(&mut self, name: &'static str, value: impl Into<Option<&'a str>>) -> Text<'_> {
        let value = value.into().unwrap_or_default();
        Text {
            rule: Rule::new(self, name),
            value: value.to_owned(),
        }
    }

    /// Commence les règles d'un nombre, obligatoire ou non.
    pub fn number(&mut self, name: &'static str, value: impl Into<Option<i64>>) -> Number<'_> {
        Number {
            rule: Rule::new(self, name),
            value: value.into(),
        }
    }

    /// Commence les règles d'un nombre à virgule, obligatoire ou non.
    pub fn decimal<const SCALE: u32>(
        &mut self,
        name: &'static str,
        value: impl Into<Option<Decimal<SCALE>>>,
    ) -> Amount<'_, SCALE> {
        Amount {
            rule: Rule::new(self, name),
            value: value.into(),
        }
    }

    /// Limite le nombre d'éléments liés à un autre.
    pub fn links(&mut self, name: &'static str, ids: &[i64]) {
        if ids.len() > MAXIMUM_LINKS {
            self.refuse(name, format!("{MAXIMUM_LINKS} éléments au maximum"));
        }
    }

    /// Ajoute une erreur trouvée par une règle du projet.
    pub fn refuse(&mut self, name: &'static str, message: impl Into<String>) {
        self.errors.push((name, message.into()));
    }

    /// Champs refusés, avec leur explication.
    #[must_use]
    pub fn errors(self) -> Vec<(&'static str, String)> {
        self.errors
    }
}

/// Un champ garde seulement sa première erreur.
#[derive(Debug)]
struct Rule<'c> {
    check: &'c mut Check,
    name: &'static str,
    is_refused: bool,
}

impl<'c> Rule<'c> {
    const fn new(check: &'c mut Check, name: &'static str) -> Self {
        Self {
            check,
            name,
            is_refused: false,
        }
    }

    fn require(&mut self, is_respected: bool, message: impl FnOnce() -> String) {
        if !is_respected && !self.is_refused {
            self.is_refused = true;
            self.check.refuse(self.name, message());
        }
    }
}

/// Règles d'un texte.
#[derive(Debug)]
pub struct Text<'c> {
    rule: Rule<'c>,
    value: String,
}

#[allow(clippy::return_self_not_must_use)]
impl Text<'_> {
    /// Refuse un texte vide ou fait d'espaces.
    pub fn required(mut self) -> Self {
        let is_filled = !self.value.trim().is_empty();
        self.rule
            .require(is_filled, || "est obligatoire".to_owned());
        self
    }

    /// Longueur minimale d'un texte écrit, en caractères.
    pub fn minimum(self, minimum: usize) -> Self {
        let is_long = self.value.chars().count() >= minimum;
        self.expect(is_long, || format!("{minimum} caractères au minimum"))
    }

    /// Longueur maximale, en caractères.
    pub fn maximum(self, maximum: usize) -> Self {
        let is_short = self.value.chars().count() <= maximum;
        self.expect(is_short, || format!("{maximum} caractères au maximum"))
    }

    /// Adresse électronique.
    pub fn email(self) -> Self {
        let is_valid = is_email(&self.value);
        self.expect(is_valid, || {
            "écrire une adresse comme nom@example.org".to_owned()
        })
    }

    /// Adresse d'une page, en `http` ou `https` : jamais du code comme `javascript:`.
    pub fn url(self) -> Self {
        let is_valid = is_url(&self.value);
        self.expect(is_valid, || {
            "écrire une adresse comme https://example.org".to_owned()
        })
    }

    /// Numéro de téléphone de 6 à 15 chiffres.
    pub fn phone(self) -> Self {
        let is_valid = is_phone(&self.value);
        self.expect(is_valid, || {
            "écrire un numéro comme +33 1 23 45 67 89".to_owned()
        })
    }

    /// Couleur, comme `#0f5c4a`.
    pub fn color(self) -> Self {
        let digits = self.value.strip_prefix('#');
        let is_valid = digits
            .is_some_and(|text| text.len() == 6 && text.bytes().all(|c| c.is_ascii_hexdigit()));
        self.expect(is_valid, || "écrire une couleur comme #0f5c4a".to_owned())
    }

    /// Nom qui sert dans une adresse, comme `mon-article`.
    pub fn slug(self) -> Self {
        let is_word = |word: &str| {
            let mut letters = word.bytes();
            !word.is_empty() && letters.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        };
        let is_valid = self.value.split('-').all(is_word);
        self.expect(is_valid, || {
            "écrire des minuscules, des chiffres et des tirets, comme mon-article".to_owned()
        })
    }

    /// Une valeur parmi celles proposées.
    pub fn one_of(self, choices: &[&str]) -> Self {
        let is_known = choices.contains(&self.value.as_str());
        self.expect(is_known, || "choisir une valeur proposée".to_owned())
    }

    /// Un champ facultatif laissé vide n'a rien à respecter.
    fn expect(mut self, is_respected: bool, message: impl FnOnce() -> String) -> Self {
        self.rule
            .require(is_respected || self.value.is_empty(), message);
        self
    }
}

/// Règles d'un nombre.
#[derive(Debug)]
pub struct Number<'c> {
    rule: Rule<'c>,
    value: Option<i64>,
}

#[allow(clippy::return_self_not_must_use)]
impl Number<'_> {
    /// Plus petite valeur acceptée.
    pub fn minimum(mut self, minimum: i64) -> Self {
        let is_respected = self.value.is_none_or(|value| value >= minimum);
        self.rule
            .require(is_respected, || format!("{minimum} au minimum"));
        self
    }

    /// Plus grande valeur acceptée.
    pub fn maximum(mut self, maximum: i64) -> Self {
        let is_respected = self.value.is_none_or(|value| value <= maximum);
        self.rule
            .require(is_respected, || format!("{maximum} au maximum"));
        self
    }
}

/// Règles d'un nombre à virgule.
#[derive(Debug)]
pub struct Amount<'c, const SCALE: u32> {
    rule: Rule<'c>,
    value: Option<Decimal<SCALE>>,
}

#[allow(clippy::return_self_not_must_use)]
impl<const SCALE: u32> Amount<'_, SCALE> {
    /// Plus petite valeur acceptée : un entier ou un [`Decimal`].
    pub fn minimum(mut self, minimum: impl Into<Decimal<SCALE>>) -> Self {
        let minimum = minimum.into();
        let is_respected = self.value.is_none_or(|value| value >= minimum);
        self.rule
            .require(is_respected, || format!("{} au minimum", minimum.short()));
        self
    }

    /// Plus grande valeur acceptée : un entier ou un [`Decimal`].
    pub fn maximum(mut self, maximum: impl Into<Decimal<SCALE>>) -> Self {
        let maximum = maximum.into();
        let is_respected = self.value.is_none_or(|value| value <= maximum);
        self.rule
            .require(is_respected, || format!("{} au maximum", maximum.short()));
        self
    }
}

/// Seul un message envoyé prouve qu'une adresse existe : ce contrôle arrête les erreurs de saisie.
fn is_email(text: &str) -> bool {
    let Some((name, domain)) = text.split_once('@') else {
        return false;
    };
    let is_plain = |c: char| c.is_alphanumeric() || "!#$%&'*+/=?^_`{|}~.-".contains(c);
    let is_name = !name.is_empty() && name.len() <= 64 && name.chars().all(is_plain);
    is_name && domain.contains('.') && is_domain(domain)
}

fn is_domain(domain: &str) -> bool {
    let is_label = |label: &str| {
        let is_edge = label.starts_with('-') || label.ends_with('-');
        !label.is_empty() && !is_edge && label.chars().all(|c| c.is_alphanumeric() || c == '-')
    };
    domain.split('.').all(is_label)
}

fn is_url(text: &str) -> bool {
    let Ok(address) = text.parse::<Uri>() else {
        return false;
    };
    // Un nom d'utilisateur dans l'adresse sert surtout à tromper le lecteur.
    let host = address.authority();
    let host = host.filter(|authority| !authority.as_str().contains('@'));
    matches!(address.scheme_str(), Some("http" | "https"))
        && host.is_some_and(|authority| !authority.host().is_empty())
}

fn is_phone(text: &str) -> bool {
    let number = text.strip_prefix('+').unwrap_or(text);
    let digits = number.bytes().filter(u8::is_ascii_digit).count();
    let is_allowed = |c: char| c.is_ascii_digit() || " .-()".contains(c);
    (6..=15).contains(&digits) && number.chars().all(is_allowed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn accepts(rule: impl Fn(Text<'_>) -> Text<'_>, value: &str) -> bool {
        let mut check = Check::new();
        rule(check.text("champ", value));
        check.errors().is_empty()
    }

    #[test]
    fn verifie_chaque_format() {
        type Case<'a> = (fn(Text<'_>) -> Text<'_>, &'a [&'a str], &'a [&'a str]);
        let cases: [Case<'_>; 5] = [
            (
                |text| text.email(),
                &["a@b.fr", "aya.mba+livres@mail.example.org"],
                &[
                    "aya", "@b.fr", "a@b", "a@b..fr", "a@-b.fr", "a b@c.fr", "a@b.fr\n",
                    "a@b@c.fr", "<a@b.fr>",
                ],
            ),
            (
                |text| text.url(),
                &["https://example.org", "http://localhost:3000/a?b=c"],
                &[
                    "example.org",
                    "/page",
                    "javascript:alert(1)",
                    "ftp://example.org",
                    "https://",
                    "https://banque.fr@pirate.fr",
                    "https://a b.fr",
                ],
            ),
            (
                |text| text.phone(),
                &["+33 1 23 45 67 89", "01.23.45.67.89", "(241) 062-34-56"],
                &[
                    "12345",
                    "+33 1 23 45 67 89 01 23 45",
                    "01 23 45 67 8a",
                    "++33123456",
                ],
            ),
            (
                |text| text.color(),
                &["#0f5c4a", "#FFFFFF"],
                &["0f5c4a", "#fff", "#12345g", "rouge"],
            ),
            (
                |text| text.slug(),
                &["mon-article", "a1"],
                &["Mon-article", "a--b", "-a", "a_b", "é"],
            ),
        ];
        for (rule, accepted, refused) in cases {
            for text in accepted {
                assert!(accepts(rule, text), "{text}");
            }
            for text in refused {
                assert!(!accepts(rule, text), "{text}");
            }
        }
    }

    #[test]
    fn compte_des_caracteres_et_non_des_octets() {
        assert!(accepts(|text| text.minimum(3).maximum(3), "été"));
        assert!(!accepts(|text| text.maximum(2), "été"));
        assert!(!accepts(|text| text.minimum(4), "été"));
    }

    #[test]
    fn garde_la_premiere_erreur_de_chaque_champ() {
        let mut check = Check::new();
        check.text("nom", " ").required().minimum(2).email();
        check.text("etat", "perdu").one_of(&["actif", "suspendu"]);
        check.number("note", 0).minimum(1).maximum(5);
        check.number("age", Some(200)).maximum(150);
        check.refuse("fin", "avant le début");
        let price = Decimal::<2>::from_units(-1);
        check.decimal("prix", price).minimum(0).maximum(5);
        check
            .decimal("poids", Decimal::<2>::from(1))
            .maximum(Decimal::from_units(50));
        check.decimal("remise", None::<Decimal<2>>).minimum(1);
        let expected = [
            ("nom", "est obligatoire"),
            ("etat", "choisir une valeur proposée"),
            ("note", "1 au minimum"),
            ("age", "150 au maximum"),
            ("fin", "avant le début"),
            ("prix", "0 au minimum"),
            ("poids", "0.5 au maximum"),
        ];
        assert_eq!(
            check.errors(),
            expected.map(|(name, text)| (name, text.to_owned()))
        );
    }

    #[test]
    fn accepte_une_valeur_facultative_absente() {
        let mut check = Check::new();
        check.text("site", None).minimum(3).url();
        check.text("etat", "").one_of(&["actif"]);
        check.number("note", None).minimum(1).maximum(5);
        assert!(check.errors().is_empty());
    }
}
