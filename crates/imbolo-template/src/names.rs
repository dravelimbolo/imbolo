//! Variables employées par un gabarit, comparées à celles de la page.
//!
//! Le compilateur connaît les types, mais pas la ligne du gabarit. Cette vérification la donne
//! pour les noms les plus simples à contrôler : les champs de la page et les boucles.

use crate::error::{Result, refuse};
use crate::parse::{Attribute, Element, Node, Source};

/// Mots qui ne sont pas des variables.
const WORDS: [&str; 17] = [
    "and", "as", "bitand", "bitor", "else", "false", "if", "in", "is", "let", "loop", "mut", "not",
    "or", "ref", "self", "true",
];
const QUOTES: [(&str, char); 6] = [
    ("&quot;", '"'),
    ("&#34;", '"'),
    ("&#39;", '\''),
    ("&apos;", '\''),
    ("\"", '"'),
    ("'", '\''),
];
const FORMS: [&str; 7] = [
    "Champ",
    "Zone",
    "Case",
    "Cases",
    "Choix",
    "ListeDeroulante",
    "OuiNon",
];

/// Vérifie tout le gabarit. `fields` contient les champs de la page.
pub(crate) fn check(nodes: &[Node<'_>], fields: &[String]) -> Result<()> {
    let mut scope: Vec<_> = fields.iter().map(String::as_str).collect();
    visit(nodes, &mut scope)
}

fn visit<'a>(nodes: &'a [Node<'_>], scope: &mut Vec<&'a str>) -> Result<()> {
    for node in nodes {
        match node {
            Node::Text(_) | Node::Comment(_) => {}
            Node::Value(value) => expression(*value, scope)?,
            Node::Element(element) => {
                let known = scope.len();
                enter(element, scope)?;
                visit(&element.children, scope)?;
                scope.truncate(known);
            }
        }
    }
    Ok(())
}

fn enter<'a>(element: &'a Element<'_>, scope: &mut Vec<&'a str>) -> Result<()> {
    let Source { text: name, offset } = element.name;
    if FORMS.contains(&name) && !scope.contains(&"form") {
        return refuse(
            offset,
            format!("<{name}> demande un champ form dans la page"),
        );
    }
    // La boucle d'abord : les autres attributs emploient ses variables.
    let is_loop = |attribute: &&Attribute<'_>| attribute.name.text == "v-for";
    if let Some(value) = element
        .attributes
        .iter()
        .find(is_loop)
        .and_then(|a| a.value)
    {
        let split = [" in ", " of "].iter();
        let split = split.filter_map(|word| value.text.find(word).map(|index| (index, word.len())));
        if let Some((index, length)) = split.min() {
            let start = index + length;
            let items = Source {
                text: &value.text[start..],
                offset: value.offset + start,
            };
            expression(items, scope)?;
            scope.extend(words(&value.text[..index]).map(|(_, name)| name));
        }
    }
    for attribute in &element.attributes {
        let (Some(value), name) = (attribute.value, attribute.name.text) else {
            continue;
        };
        if ["v-if", "v-else-if"].contains(&name) {
            // `let Some(prix) = prix` : le motif crée des variables.
            if let Some((pattern, _)) = value
                .text
                .split_once('=')
                .filter(|(pattern, _)| pattern.trim_start().starts_with("let "))
            {
                scope.extend(words(pattern).map(|(_, name)| name));
            }
            expression(value, scope)?;
        } else if name.starts_with([':']) || name.starts_with("v-bind:") {
            let is_key = [":key", "v-bind:key"].contains(&name);
            if !is_key {
                expression(value, scope)?;
            }
        }
    }
    Ok(())
}

fn expression(source: Source<'_>, scope: &[&str]) -> Result<()> {
    for (index, name) in words(source.text) {
        if !scope.contains(&name) {
            let mut known = scope.to_vec();
            known.sort_unstable();
            known.dedup();
            let known = known.join(", ");
            let message = format!("variable inconnue : {name}. Variables disponibles : {known}");
            return refuse(source.offset + index, message);
        }
    }
    Ok(())
}

/// Variables d'une expression, avec leur position. Un champ, une fonction, un type et le
/// contenu d'un texte n'en font pas partie.
fn words(text: &str) -> impl Iterator<Item = (usize, &str)> {
    let mut index = 0;
    let mut quote = None;
    std::iter::from_fn(move || {
        while let Some(first) = text[index..].chars().next() {
            let (start, rest) = (index, &text[index..]);
            if let Some((written, found)) = QUOTES.iter().find(|(q, _)| rest.starts_with(q)) {
                index += written.len();
                quote = match quote {
                    None => Some(*found),
                    Some(open) if open == *found => None,
                    Some(open) => Some(open),
                };
                continue;
            }
            if quote.is_some() && first == '\\' {
                index += 1 + rest.chars().nth(1).map_or(0, char::len_utf8);
                continue;
            }
            // `&amp;`, `&lt;` et `&gt;` : leur nom n'est pas une variable.
            if first == '&'
                && ["&amp;", "&lt;", "&gt;"]
                    .iter()
                    .any(|e| rest.starts_with(e))
            {
                index += rest.find(';').map_or(1, |end| end + 1);
                continue;
            }
            let is_word = |c: char| c.is_alphanumeric() || c == '_';
            if !is_word(first) {
                index += first.len_utf8();
                continue;
            }
            let length = rest.find(|c| !is_word(c)).unwrap_or(rest.len());
            index += length;
            let (word, after) = rest.split_at(length);
            let before = text[..start].trim_end();
            let is_field =
                before.ends_with("::") || before.ends_with('.') && !before.ends_with("..");
            let is_path = ["(", "::", "!("].iter().any(|next| after.starts_with(next));
            let is_variable = word.starts_with(|c: char| c.is_lowercase() || c == '_');
            if quote.is_none() && !is_field && !is_path && is_variable && !WORDS.contains(&word) {
                return Some((start, word));
            }
        }
        None
    })
}
