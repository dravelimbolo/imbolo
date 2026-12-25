//! Pagination d'une liste.

use super::List;

/// Éléments montrés parmi tous ceux trouvés, avec les autres pages.
#[derive(Debug)]
pub struct Span {
    total: Option<u64>,
    first: u64,
    last: u64,
    /// Page affichée, à partir de zéro.
    pub page: u64,
    /// Adresses des pages voisines, vides s'il n'y en a pas.
    pub previous: String,
    /// Adresse de la page suivante.
    pub next: String,
    /// Numéros proposés.
    pub links: Vec<Step>,
}

/// Page proposée. Sans adresse, elle marque un saut.
#[derive(Debug)]
pub struct Step {
    /// Numéro montré, à partir de un.
    pub number: u64,
    /// Adresse, vide pour un saut.
    pub address: String,
    /// Vrai pour la page affichée.
    pub is_current: bool,
}

impl Span {
    /// Étendue de la page `page`, qui montre `shown` éléments sur `size` au plus.
    #[must_use]
    pub fn new(list: &List, page: u64, size: u64, shown: u64, total: Option<u64>) -> Self {
        let first = page.saturating_mul(size);
        let last = first.saturating_add(shown);
        let has_next = total.map_or(shown == size, |total| last < total);
        let count = total.map_or(0, |total| total.div_ceil(size));
        let links = pages(page, count).into_iter().map(|found| Step {
            number: found.map_or(0, |number| number + 1),
            address: found.map_or_else(String::new, |number| list.at(number)),
            is_current: found == Some(page),
        });
        let near = |page: Option<u64>| page.map_or_else(String::new, |page| list.at(page));
        Self {
            total,
            first: first.saturating_add(1),
            last,
            page,
            previous: near(page.checked_sub(1)),
            next: near(page.checked_add(1).filter(|_| has_next)),
            links: links.collect(),
        }
    }

    /// Vide si la liste n'annonce pas son total.
    #[must_use]
    pub fn text(&self) -> String {
        let text = |total| format!("{} à {} sur {total}", self.first, self.last);
        self.total.map(text).unwrap_or_default()
    }

    /// Vrai si la liste tient sur une page.
    #[must_use]
    pub fn is_alone(&self) -> bool {
        self.previous.is_empty() && self.next.is_empty()
    }
}

/// Pages proposées : la première, la dernière et celles autour. `None` marque un saut.
fn pages(page: u64, count: u64) -> Vec<Option<u64>> {
    let mut found: Vec<Option<u64>> = Vec::new();
    let near = page.saturating_sub(1)..page.saturating_add(2).min(count);
    let mut wanted: Vec<_> = near.chain([0, count.saturating_sub(1)]).collect();
    wanted.sort_unstable();
    wanted.dedup();
    for number in wanted.into_iter().filter(|number| *number < count) {
        let last = found.last().copied().flatten();
        match last {
            Some(last) if number == last + 2 => found.push(Some(last + 1)),
            Some(last) if number > last + 2 => found.push(None),
            _ => {}
        }
        found.push(Some(number));
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn propose_les_pages_utiles() {
        let shown = |page, count| {
            let pages = pages(page, count).into_iter();
            let texts = pages.map(|page| page.map_or("…".to_owned(), |page| page.to_string()));
            texts.collect::<Vec<_>>().join(" ")
        };
        assert_eq!(shown(0, 0), "");
        assert_eq!(shown(0, 1), "0");
        assert_eq!(shown(0, 9), "0 1 … 8");
        assert_eq!(shown(2, 9), "0 1 2 3 … 8");
        assert_eq!(shown(5, 9), "0 … 4 5 6 7 8");
        assert_eq!(shown(400, 9), "0 … 8");
    }
}
