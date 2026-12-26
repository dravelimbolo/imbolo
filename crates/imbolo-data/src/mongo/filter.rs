//! Critères d'une liste.

use mongodb::bson::{Bson, Document, doc};

/// MongoDB refuse une expression de plus de 32 764 octets, et chaque lettre peut en prendre deux.
const MAXIMUM_TEXT: usize = 16_000;

/// Conditions que tous les éléments gardés remplissent. Sans condition, tout est gardé.
#[derive(Debug, Clone, Default)]
pub struct Filter(Vec<Document>);

impl Filter {
    /// Ne réduit encore rien.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Garde les éléments dont l'un des champs contient ce texte, sans tenir compte des majuscules.
    ///
    /// Un texte vide ne filtre rien.
    #[must_use]
    pub fn containing(mut self, text: &str, fields: &[&str]) -> Self {
        let text = text.trim();
        if text.is_empty() {
            return self;
        }
        // Aucun champ n'est aussi long, et aucun ne contient ce caractère.
        if text.len() > MAXIMUM_TEXT || text.contains('\0') {
            self.0.push(doc! { "_id": { "$exists": false } });
            return self;
        }
        let text = escaped(text);
        let fields = fields
            .iter()
            .map(|field| doc! { *field: { "$regex": &text, "$options": "i" } });
        self.0.push(doc! { "$or": fields.collect::<Vec<_>>() });
        self
    }

    /// Garde les éléments qui ont exactement cette valeur. `None` ne filtre rien.
    #[must_use]
    pub fn equal(mut self, field: &str, value: Option<impl Into<Bson>>) -> Self {
        if let Some(value) = value {
            // `$eq` : une valeur ne devient jamais un opérateur.
            self.0.push(doc! { field: { "$eq": value.into() } });
        }
        self
    }

    /// Ajoute une condition écrite à la main.
    #[must_use]
    pub fn matching(mut self, condition: Document) -> Self {
        self.0.push(condition);
        self
    }

    pub(super) fn document(&self) -> Document {
        if self.0.is_empty() {
            return doc! {};
        }
        doc! { "$and": &self.0 }
    }
}

/// Rend littéral chaque signe que l'expression comprendrait.
fn escaped(text: &str) -> String {
    let mut pattern = String::new();
    for letter in text.chars() {
        if letter.is_ascii() && !letter.is_ascii_alphanumeric() {
            pattern.push('\\');
        }
        pattern.push(letter);
    }
    pattern
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn un_texte_reste_un_texte() {
        assert_eq!(escaped("a.*(b)$ é_1"), "a\\.\\*\\(b\\)\\$\\ é\\_1");
        let filter = Filter::new().equal("nom", Some("{\"$ne\": 1}"));
        assert_eq!(
            filter.document(),
            doc! { "$and": [{ "nom": { "$eq": "{\"$ne\": 1}" } }] }
        );
    }

    #[test]
    fn une_valeur_absente_ne_filtre_rien() {
        let filter = Filter::new().containing("  ", &["nom"]);
        let filter = filter.equal("complet", None::<bool>);
        assert_eq!(filter.document(), doc! {});
    }
}
