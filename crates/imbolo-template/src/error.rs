//! Erreur située dans un gabarit.

/// Raison d'un refus, avec sa position en octets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Problem {
    pub offset: usize,
    pub message: String,
}

pub(crate) type Result<T> = std::result::Result<T, Problem>;

pub(crate) fn refuse<T>(offset: usize, message: impl Into<String>) -> Result<T> {
    Err(Problem {
        offset,
        message: message.into(),
    })
}

impl Problem {
    /// Ligne et colonne, comptées à partir de 1.
    pub fn position(&self, text: &str) -> (usize, usize) {
        let before = text.get(..self.offset).unwrap_or(text);
        let line = before.matches('\n').count() + 1;
        let start = before.rfind('\n').map_or(0, |index| index + 1);
        (line, before[start..].chars().count() + 1)
    }
}
