//! Dépendances déclarées dans les fichiers `Cargo.toml`.

use std::path::Path;

use toml_edit::{Document, Item, TableLike};

use crate::rules::Scope;
use crate::{AnalysisError, Violation, sources};

const SECTIONS: [&str; 3] = ["dependencies", "dev-dependencies", "build-dependencies"];

pub(crate) fn check(root: &Path, scope: &Scope<'_>) -> Result<Vec<Violation>, AnalysisError> {
    let file = scope.directory().join("Cargo.toml");
    let text = sources::read(root, &file)?;
    let document = Document::parse(text.as_str()).map_err(|error| AnalysisError::Syntax {
        path: file.clone(),
        line: line_of(&text, error.span()),
        message: error.message().to_owned(),
    })?;
    let mut violations = Vec::new();
    for section in sections(document.as_table()) {
        for (name, item) in section.iter() {
            let package = item.get("package").and_then(Item::as_str).unwrap_or(name);
            if let Some(message) = scope.refuse_crate(package) {
                let line = line_of(&text, section.key(name).and_then(toml_edit::Key::span));
                violations.push(Violation {
                    file: file.clone(),
                    line,
                    message,
                });
            }
        }
    }
    Ok(violations)
}

fn sections(table: &dyn TableLike) -> Vec<&dyn TableLike> {
    let mut found: Vec<_> = SECTIONS
        .iter()
        .filter_map(|name| table.get(name)?.as_table_like())
        .collect();
    if let Some(targets) = table.get("target").and_then(Item::as_table_like) {
        let tables = targets
            .iter()
            .filter_map(|(_, target)| target.as_table_like());
        found.extend(tables.flat_map(sections));
    }
    found
}

fn line_of(text: &str, span: Option<std::ops::Range<usize>>) -> usize {
    let start = span.map_or(0, |range| range.start.min(text.len()));
    text.as_bytes()[..start]
        .iter()
        .filter(|byte| **byte == b'\n')
        .count()
        + 1
}
