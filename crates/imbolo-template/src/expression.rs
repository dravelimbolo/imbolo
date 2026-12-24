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
const FORBIDDEN: [(&str, &str); 7] = [
    (
        "=>",
        "une fonction n'est pas acceptée : préparer la valeur en Rust",
    ),
    ("`", "écrire \"texte\" ~ valeur pour assembler un texte"),
    (
        "?",
        "écrire v-if et v-else, ou préparer la valeur en Rust. Dans une propriété, a ? b : c choisit entre deux textes fixes",
    ),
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
/// Formes acceptées, avec leur écriture en Rust.
///
/// Un texte n'a pas de `iter` : sa longueur en octets tromperait, elle est donc refusée.
const REWRITTEN: [(&str, &str); 4] = [
    ("===", "=="),
    ("!==", "!="),
    ("||", "||"),
    (LENGTH, ".iter().len()"),
];
const LENGTH: &str = ".length";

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
        } else if let Some((written, rust)) = REWRITTEN.iter().find(|(w, _)| is_form(rest, w)) {
            output.push_str(rust);
            index += written.len();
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
    if !matches!(quote, Some('"' | '\'')) {
        return refuse(offset, "ce n'est pas un texte");
    }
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

/// `.length` ne doit pas être le début d'un autre nom, ni une méthode.
fn is_form(text: &str, form: &str) -> bool {
    let Some(rest) = text.strip_prefix(form) else {
        return false;
    };
    let is_name = |c: char| c.is_alphanumeric() || c == '_' || c == '(';
    form != LENGTH || !rest.starts_with(is_name)
}

/// Les trois parties de `condition ? oui : non`.
fn choice<'a>(source: Source<'a>) -> Option<[Source<'a>; 3]> {
    let text = source.text;
    let mut quote = None;
    let mut depth = 0_i32;
    let mut marks = Vec::new();
    let mut letters = text.char_indices().peekable();
    while let Some((index, letter)) = letters.next() {
        match (quote, letter) {
            (Some(_), '\\') => drop(letters.next()),
            (Some(open), _) if open == letter => quote = None,
            (Some(_), _) => {}
            (None, '"' | '\'') => quote = Some(letter),
            (None, '(' | '[') => depth += 1,
            (None, ')' | ']') => depth -= 1,
            (None, '?') if depth == 0 => marks.push((index, letter)),
            // `::` appartient à un chemin de Rust.
            (None, ':') if letters.next_if(|(_, next)| *next == ':').is_some() => {}
            (None, ':') if depth == 0 => marks.push((index, letter)),
            _ => {}
        }
    }
    let [(first, '?'), (second, ':')] = marks[..] else {
        return None;
    };
    let part = |start: usize, end: usize| Source {
        text: &text[start..end],
        offset: source.offset + start,
    };
    Some([
        part(0, first),
        part(first + 1, second),
        part(second + 1, text.len()),
    ])
}

/// Affiche une valeur, ou l'une des deux de `condition ? oui : non`.
pub(crate) fn shown(source: Source<'_>) -> Result<String> {
    let Some([condition, yes, no]) = choice(source) else {
        return Ok(format!("{{{{ {} }}}}", translate(source)?));
    };
    let (condition, yes, no) = (translate(condition)?, translate(yes)?, translate(no)?);
    Ok(format!(
        "{{% if {condition} %}}{{{{ {yes} }}}}{{% else %}}{{{{ {no} }}}}{{% endif %}}"
    ))
}

/// Comme `shown`, pour un attribut.
pub(crate) fn shown_attribute(source: Source<'_>) -> Result<String> {
    let text = decode(source)?;
    shown(Source {
        text: &text,
        offset: source.offset,
    })
}

/// Valeur donnée à un composant. Un choix se fait seulement entre deux textes fixes : des
/// valeurs de types différents ne peuvent pas partager un paramètre.
pub(crate) fn argument(source: Source<'_>) -> Result<String> {
    let text = decode(source)?;
    let source = Source {
        text: &text,
        offset: source.offset,
    };
    let is_text = |part: &Source<'_>| {
        let part = part.text.trim();
        string(part, 0).is_ok_and(|(_, length)| length == part.len())
    };
    match choice(source) {
        Some([condition, yes, no]) if is_text(&yes) && is_text(&no) => Ok(format!(
            "({}).then_some({}).unwrap_or({})",
            translate(condition)?,
            translate(yes)?,
            translate(no)?
        )),
        _ => translate(source),
    }
}
