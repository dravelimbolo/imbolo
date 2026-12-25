//! Liste cherchée, triée et filtrée, avec des liens qui gardent les critères.

use crate::input::FormState;

/// Paramètre d'ordre d'une liste.
const SORT: &str = "sort";

/// Critères d'une page de liste, à donner au gabarit.
#[derive(Clone)]
pub struct List {
    /// Valeurs du formulaire de recherche.
    pub form: FormState,
    path: &'static str,
    /// Paramètres qui réduisent la liste.
    filters: &'static [&'static str],
}

impl List {
    /// Liste placée à `path`. Seuls l'ordre et les paramètres de `filters` passent d'une page à
    /// l'autre.
    #[must_use]
    pub const fn new(
        path: &'static str,
        filters: &'static [&'static str],
        form: FormState,
    ) -> Self {
        Self {
            form,
            path,
            filters,
        }
    }

    /// Indique si un critère réduit la liste.
    #[must_use]
    pub fn is_filtered(&self) -> bool {
        self.filters
            .iter()
            .any(|name| !self.form.value(name).is_empty())
    }

    /// Indique si un filtre, en plus du texte cherché, réduit la liste.
    #[must_use]
    pub fn is_narrowed(&self) -> bool {
        let filters = self.filters.iter().filter(|name| **name != "search");
        filters
            .into_iter()
            .any(|name| !self.form.value(name).is_empty())
    }

    /// Adresse d'une page, avec les mêmes critères.
    #[must_use]
    pub fn at(&self, page: u64) -> String {
        self.address(self.form.value(SORT), page)
    }

    /// Adresse de la première page triée sur cette colonne. Un second clic inverse l'ordre.
    #[must_use]
    pub fn sorted(&self, column: &str) -> String {
        let is_ascending = self.form.value(SORT) == column;
        let sort = if is_ascending {
            format!("-{column}")
        } else {
            column.to_owned()
        };
        self.address(&sort, 0)
    }

    /// Valeur de `aria-sort` pour cette colonne.
    #[must_use]
    pub fn direction(&self, column: &str) -> &'static str {
        let sort = self.form.value(SORT);
        match (sort == column, sort.strip_prefix('-') == Some(column)) {
            (true, _) => "ascending",
            (_, true) => "descending",
            _ => "none",
        }
    }

    fn address(&self, sort: &str, page: u64) -> String {
        let filters = self
            .filters
            .iter()
            .map(|name| (*name, self.form.value(name)));
        let page = if page == 0 {
            String::new()
        } else {
            page.to_string()
        };
        let pairs = filters.chain([(SORT, sort), ("page", &page)]);
        let pairs: Vec<_> = pairs.filter(|(_, text)| !text.is_empty()).collect();
        // Des textes se convertissent toujours.
        let query = serde_urlencoded::to_string(pairs).unwrap_or_default();
        if query.is_empty() {
            self.path.to_owned()
        } else {
            format!("{}?{query}", self.path)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(values: &[(&str, &str)]) -> List {
        let form = FormState::filled(values.iter().copied());
        List::new("/produits", &["search", "actif"], form)
    }

    #[test]
    fn garde_les_criteres_entre_les_pages() {
        let found = list(&[
            ("search", "l'été & #1"),
            ("sort", "-prix"),
            ("avis", "cree"),
        ]);
        assert!(found.is_filtered());
        let kept = "/produits?search=l%27%C3%A9t%C3%A9+%26+%231&sort=-prix";
        assert_eq!(found.at(0), kept);
        assert_eq!(found.at(2), format!("{kept}&page=2"));
        assert_eq!(list(&[("page", "3"), ("inconnu", "1")]).at(0), "/produits");
    }

    #[test]
    fn inverse_l_ordre_au_second_clic() {
        let first = list(&[("page", "3")]);
        assert_eq!(
            (first.direction("prix"), first.is_filtered()),
            ("none", false)
        );
        assert_eq!(first.sorted("prix"), "/produits?sort=prix");
        let second = list(&[("sort", "prix")]);
        assert_eq!(second.direction("prix"), "ascending");
        assert_eq!(second.sorted("prix"), "/produits?sort=-prix");
        let third = list(&[("sort", "-prix")]);
        assert_eq!(third.direction("prix"), "descending");
        assert_eq!(third.sorted("prix"), "/produits?sort=prix");
        assert_eq!(third.direction("pri"), "none");
    }
}
