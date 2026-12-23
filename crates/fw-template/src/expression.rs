//! Expressions placées dans `{{ }}` et dans les attributs.
//!
//! Elles suivent les règles d'Askama, proches de Rust. Une forme propre à JavaScript est
//! refusée avec son équivalent, car elle serait mal comprise.

use std::borrow::Cow;

use crate::error::{Result, refuse};
use crate::parse::Source;

const ENTITIES: [(&str, &str); 7] = [
    ("&quot;", "\""),
    ("&#34;", "\""),
    ("&#39;", "'"),
    ("&apos;", "'"),
    ("&lt;", "<"),
    ("&gt;", ">"),
    ("&amp;", "&"),
];

/// Formes refusées hors d'une chaîne, de la plus longue à la plus courte.
const FORBIDDEN: [(&str, &str); 9] = [
    ("===", "écrire =="),
    ("!==", "écrire !="),
    (
        "=>",
        "une fonction n'est pas acceptée : préparer la valeur en Rust",
    ),
    ("`", "écrire \"texte\" ~ valeur pour assembler un texte"),
    ("?", "écrire v-if et v-else, ou préparer la valeur en Rust"),
    (
        "|",
        "les filtres ne sont pas acceptés : préparer la valeur en Rust",
    ),
    (
        "{",
        "un objet n'est pas accepté : préparer la valeur en Rust",
    ),
    (
        "}",
        "un objet n'est pas accepté : préparer la valeur en Rust",
    ),
    (";", "une seule expression est acceptée"),
];
/// Doublés, ces caractères ont un autre sens.
const ALLOWED: [&str; 1] = ["||"];

/// Rend l'expression pour Askama.
pub(crate) fn translate(source: Source<'_>) -> Result<String> {
    let text = source.text;
    if text.trim().is_empty() {
        return refuse(source.offset, "l'expression est vide");
    }
    let mut output = String::new();
    let mut index = 0;
    while let Some(first) = text[index..].chars().next() {
        let rest = &text[index..];
        if first == '"' || first == '\'' {
            let (literal, length) = string(rest, source.offset + index)?;
            output.push_str(&literal);
            index += length;
        } else if let Some(allowed) = ALLOWED.iter().find(|allowed| rest.starts_with(**allowed)) {
            output.push_str(allowed);
            index += allowed.len();
        } else if let Some((form, advice)) = FORBIDDEN.iter().find(|(f, _)| rest.starts_with(f)) {
            return refuse(
                source.offset + index,
                format!("{form} n'est pas accepté : {advice}"),
            );
        } else {
            // Un saut de ligne décalerait les lignes suivantes : la balise les compte déjà.
            output.push(if first == '\n' { ' ' } else { first });
            index += first.len_utf8();
        }
    }
    Ok(output.trim().to_owned())
}

/// Lit une chaîne, avec l'un ou l'autre guillemet. Rend aussi sa longueur d'origine.
fn string(text: &str, offset: usize) -> Result<(String, usize)> {
    let mut letters = text.char_indices();
    let quote = letters.next().map(|(_, quote)| quote);
    let mut content = String::new();
    while let Some((index, letter)) = letters.next() {
        match letter {
            _ if Some(letter) == quote => return Ok((literal(&content), index + 1)),
            '\\' => match letters.next() {
                Some((_, escaped @ ('\\' | '"' | '\''))) => content.push(escaped),
                Some((_, 'n')) => content.push('\n'),
                _ => return refuse(offset + index, "échappement inconnu dans ce texte"),
            },
            _ => content.push(letter),
        }
    }
    refuse(offset, "ce texte n'est pas fermé")
}

/// Texte écrit comme une chaîne pour Askama.
pub(crate) fn literal(text: &str) -> String {
    let text = text.replace('\\', "\\\\").replace('"', "\\\"");
    format!("\"{}\"", text.replace('\n', "\\n"))
}

/// Remplace les entités HTML d'un texte qui sera de nouveau protégé à l'affichage.
pub(crate) fn decode(source: Source<'_>) -> Result<Cow<'_, str>> {
    if !source.text.contains('&') {
        return Ok(Cow::Borrowed(source.text));
    }
    let mut output = String::new();
    let mut index = 0;
    while let Some(first) = source.text[index..].chars().next() {
        let rest = &source.text[index..];
        if let Some((entity, letter)) = ENTITIES.iter().find(|(e, _)| rest.starts_with(e)) {
            output.push_str(letter);
            index += entity.len();
            continue;
        }
        if is_entity(rest) {
            return refuse(source.offset + index, "écrire directement ce caractère");
        }
        output.push(first);
        index += first.len_utf8();
    }
    Ok(Cow::Owned(output))
}

fn is_entity(text: &str) -> bool {
    let Some(name) = text.strip_prefix('&').and_then(|text| text.split_once(';')) else {
        return false;
    };
    !name.0.is_empty()
        && name
            .0
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '#')
}

/// Expression d'un attribut, où les guillemets peuvent être écrits `&quot;`.
pub(crate) fn attribute(source: Source<'_>) -> Result<String> {
    let text = decode(source)?;
    translate(Source {
        text: &text,
        offset: source.offset,
    })
}
