//! Phrases traduites dans une langue.

use std::borrow::Cow;
use std::collections::BTreeMap;

/// Traductions d'une langue.
#[derive(Debug, Clone, Default)]
pub(super) struct Catalog {
    texts: BTreeMap<String, String>,
    /// Phrases qui contiennent des valeurs, de la plus précise à la plus générale.
    patterns: Vec<Pattern>,
}

/// Phrase comme `{nom} {id} introuvable`.
#[derive(Debug, Clone)]
struct Pattern {
    start: String,
    /// Nom de chaque valeur et texte qui la suit.
    values: Vec<(String, String)>,
    translation: String,
}

impl Catalog {
    pub(super) fn add(&mut self, text: &str) -> Result<(), toml_edit::de::Error> {
        let texts: BTreeMap<String, String> = toml_edit::de::from_str(text)?;
        self.texts.extend(texts);
        let patterns = self.texts.iter();
        self.patterns = patterns
            .filter_map(|(key, translation)| Pattern::new(key, translation))
            .collect();
        self.patterns
            .sort_by_key(|pattern| std::cmp::Reverse(pattern.precision()));
        Ok(())
    }

    pub(super) fn translate<'a>(&'a self, text: &'a str) -> Cow<'a, str> {
        if let Some(translation) = self.texts.get(text) {
            return translation.into();
        }
        let mut patterns = self.patterns.iter();
        let found = patterns.find_map(|pattern| pattern.translate(text));
        found.map_or(Cow::Borrowed(text), Cow::Owned)
    }
}

impl Pattern {
    fn new(key: &str, translation: &str) -> Option<Self> {
        let mut parts = key.split('{');
        let start = parts.next()?.to_owned();
        let values: Option<Vec<_>> = parts
            .map(|part| {
                let (name, after) = part.split_once('}')?;
                Some((name.to_owned(), after.to_owned()))
            })
            .collect();
        let values = values.filter(|values| !values.is_empty())?;
        Some(Self {
            start,
            values,
            translation: translation.to_owned(),
        })
    }

    /// Nombre de lettres imposées.
    fn precision(&self) -> usize {
        let after = self.values.iter().map(|(_, after)| after.len());
        self.start.len() + after.sum::<usize>()
    }

    fn translate(&self, text: &str) -> Option<String> {
        let mut rest = text.strip_prefix(&*self.start)?;
        let mut found = Vec::new();
        for (index, (name, after)) in self.values.iter().enumerate() {
            let is_last = index + 1 == self.values.len();
            let (value, next) = if is_last {
                (rest.strip_suffix(&**after)?, "")
            } else {
                rest.split_once(&**after)?
            };
            if value.is_empty() {
                return None;
            }
            found.push((&**name, value));
            rest = next;
        }
        Some(self.fill(&found))
    }

    /// Une seule lecture : une valeur qui contient des accolades n'est pas interprétée.
    fn fill(&self, values: &[(&str, &str)]) -> String {
        let mut parts = self.translation.split('{');
        let mut text = parts.next().unwrap_or_default().to_owned();
        for part in parts {
            let known = part.split_once('}').and_then(|(name, after)| {
                let mut values = values.iter();
                let (_, value) = values.find(|(known, _)| *known == name)?;
                Some((value, after))
            });
            if let Some((value, after)) = known {
                text.push_str(value);
                text.push_str(after);
            } else {
                text.push('{');
                text.push_str(part);
            }
        }
        text
    }
}
