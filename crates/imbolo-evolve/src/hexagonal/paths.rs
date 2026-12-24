//! Chemins qui désignent une couche.

use std::collections::BTreeMap;
use std::ops::Range;

use super::tokens::Token;

/// Dossiers du N-tiers et leur place en hexagonal.
pub(super) const MOVES: [(&str, &str); 4] = [
    ("models", "domain"),
    ("services", "application"),
    ("repositories", "adapters::persistence"),
    ("controllers", "adapters::http"),
];
pub(super) const STORAGE: &str = "repositories";
pub(super) const SERVICE: &str = "application";

pub(super) fn destination(layer: &str) -> Option<&'static str> {
    let (_, new) = MOVES.iter().find(|(old, _)| *old == layer)?;
    Some(new)
}

/// Traits du stockage, par chemin dans leur couche, avec leur nouveau fichier.
pub(super) type Ports = BTreeMap<Vec<String>, Vec<String>>;

/// Depuis où un fichier désigne les couches d'un module.
#[derive(Clone, Copy)]
pub(super) enum View<'a> {
    /// Fichier du module, à cette profondeur sous la racine de sa crate.
    Inside(usize),
    /// Autre crate, qui désigne le module par son nom.
    Outside(&'a str),
}

/// Endroit où un chemin nomme une couche.
pub(super) struct Site {
    /// Position du nom de la couche.
    layer: usize,
    /// Début du texte à remplacer, avant la couche pour un chemin relatif.
    start: usize,
    is_import: bool,
}

pub(super) fn sites(tokens: &[Token], view: View<'_>) -> Vec<Site> {
    let mut found = Vec::new();
    let mut is_import = false;
    for (index, token) in tokens.iter().enumerate() {
        match token.text.as_str() {
            "use" => is_import = text(tokens, index + 1) != "<",
            ";" => is_import = false,
            _ => {}
        }
        let continues = index > 0 && matches!(text(tokens, index - 1), "::" | "." | "mod");
        if continues {
            continue;
        }
        let Some((next, is_relative)) = after_root(tokens, index, view) else {
            continue;
        };
        let starts = if text(tokens, next) == "{" {
            branches(tokens, next)
        } else {
            vec![next]
        };
        let layers = starts
            .into_iter()
            .filter(|start| destination(text(tokens, *start)).is_some());
        found.extend(layers.map(|layer| Site {
            layer,
            start: if is_relative { index } else { layer },
            is_import,
        }));
    }
    found
}

/// Position qui suit la racine de la crate, et si cette racine est écrite avec `super`.
fn after_root(tokens: &[Token], index: usize, view: View<'_>) -> Option<(usize, bool)> {
    let is_followed = text(tokens, index + 1) == "::";
    let name = text(tokens, index);
    match view {
        View::Outside(module) => (name == module && is_followed).then_some((index + 2, false)),
        View::Inside(_) if name == "crate" => is_followed.then_some((index + 2, false)),
        View::Inside(depth) if name == "super" => {
            let mut next = index;
            let mut parents = 0;
            while text(tokens, next) == "super" && text(tokens, next + 1) == "::" {
                next += 2;
                parents += 1;
            }
            (parents >= depth && text(tokens, next) != "{").then_some((next, true))
        }
        View::Inside(0) if name == "self" => is_followed.then_some((index + 2, false)),
        View::Inside(0) => is_followed.then_some((index, false)),
        View::Inside(_) => None,
    }
}

fn text(tokens: &[Token], index: usize) -> &str {
    tokens.get(index).map_or("", |token| &token.text)
}

/// Débuts des branches d'un groupe `{a, b}`.
fn branches(tokens: &[Token], open: usize) -> Vec<usize> {
    let mut starts = vec![open + 1];
    let mut depth = 0;
    for index in open..tokens.len() {
        match text(tokens, index) {
            "{" => depth += 1,
            "}" => depth -= 1,
            "," if depth == 1 => starts.push(index + 1),
            _ => {}
        }
        if depth == 0 {
            break;
        }
    }
    starts.retain(|start| text(tokens, *start) != "}");
    starts
}

impl Site {
    pub fn layer<'a>(&self, tokens: &'a [Token]) -> &'a str {
        text(tokens, self.layer)
    }

    pub fn line(&self, tokens: &[Token]) -> usize {
        tokens[self.layer].line
    }

    /// Chemins désignés, à partir de la couche non comprise.
    pub fn targets(&self, tokens: &[Token]) -> Vec<Vec<String>> {
        let mut found = Vec::new();
        expand(tokens, self.layer, &[], &mut found);
        for path in &mut found {
            path.remove(0);
        }
        found
    }

    /// Corrections de ce chemin, ou `None` s'il mélange un trait déplacé et le reste.
    pub fn edits(&self, tokens: &[Token], ports: &Ports) -> Option<Vec<(Range<usize>, String)>> {
        let layer = self.layer(tokens);
        let targets = self.targets(tokens);
        let moved: Vec<_> = targets
            .iter()
            .filter_map(|target| port(ports, target).filter(|_| layer == STORAGE))
            .collect();
        let (new, end) = if moved.is_empty() {
            (destination(layer)?.to_owned(), self.layer)
        } else {
            let (module, home) = *moved.first()?;
            let is_uniform =
                moved.len() == targets.len() && moved.iter().all(|m| *m == (module, home));
            let end = self.layer + 2 * module.len();
            let is_direct = (1..=module.len())
                .all(|step| text(tokens, self.layer + 2 * step) == module[step - 1]);
            if !(is_uniform && is_direct) {
                return None;
            }
            let path = std::iter::once(SERVICE).chain(home.iter().map(String::as_str));
            (path.collect::<Vec<_>>().join("::"), end)
        };
        let prefix = if self.start == self.layer {
            ""
        } else {
            "crate::"
        };
        let mut edits = Vec::new();
        let mut alias = "";
        if self.is_import && moved.is_empty() {
            // Le nom importé reste celui que le code utilise.
            match (text(tokens, end + 1), text(tokens, end + 2)) {
                ("::", "{") => {
                    let own = branches(tokens, end + 2).into_iter().filter(|start| {
                        text(tokens, *start) == "self" && text(tokens, *start + 1) != "as"
                    });
                    edits.extend(
                        own.map(|start| (tokens[start].range.clone(), format!("self as {layer}"))),
                    );
                }
                ("::" | "as", _) => {}
                _ => alias = layer,
            }
        }
        let alias = if alias.is_empty() {
            String::new()
        } else {
            format!(" as {alias}")
        };
        let range = tokens[self.start].range.start..tokens[end].range.end;
        edits.push((range, format!("{prefix}{new}{alias}")));
        Some(edits)
    }
}

/// Module d'origine et nouveau fichier du trait désigné par un chemin.
fn port<'a>(ports: &'a Ports, target: &[String]) -> Option<(&'a [String], &'a Vec<String>)> {
    let (path, home) = ports.iter().find(|(path, _)| target.starts_with(path))?;
    Some((&path[..path.len() - 1], home))
}

fn expand(tokens: &[Token], index: usize, prefix: &[String], found: &mut Vec<Vec<String>>) {
    if text(tokens, index) == "{" {
        for start in branches(tokens, index) {
            expand(tokens, start, prefix, found);
        }
        return;
    }
    let path = [prefix, &[text(tokens, index).to_owned()]].concat();
    let is_generic = text(tokens, index + 2) == "<";
    if text(tokens, index + 1) == "::" && !is_generic {
        expand(tokens, index + 2, &path, found);
    } else {
        found.push(path);
    }
}
