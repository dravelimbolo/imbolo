//! Composants, traduits en macros de `composants.html`.
//!
//! Les composants fournis ont les noms et les propriétés de ceux du client Vue. Un composant
//! ajouté par le projet donne ses propriétés à la macro du même nom.

use crate::error::{Problem, Result, refuse};
use crate::expression::{self, literal};
use crate::parse::{Attribute, Element, Node, Source};

/// Ce que devient le contenu placé entre les deux balises.
enum Content {
    None,
    /// Texte donné à ce paramètre.
    Text(&'static str),
    /// Éléments affichés par la macro.
    Elements,
}

struct Known {
    name: &'static str,
    /// Propriété, puis paramètre de la macro.
    properties: &'static [(&'static str, &'static str)],
    has_form: bool,
    content: Content,
}

const fn known(
    name: &'static str,
    properties: &'static [(&'static str, &'static str)],
    has_form: bool,
    content: Content,
) -> Known {
    Known {
        name,
        properties,
        has_form,
        content,
    }
}

const GENRE: (&str, &str) = ("genre", "genre");
const NOM: (&str, &str) = ("nom", "nom");
const LIBELLE: (&str, &str) = ("libelle", "libelle");
const TITRE: (&str, &str) = ("titre", "titre");
const FILTRE: (&str, &str) = ("filtre", "filtre");
/// Le contraire du paramètre `requis`.
const OPTIONAL: &str = "facultatif";
const FIELD: [(&str, &str); 7] = [
    NOM,
    LIBELLE,
    ("type", "genre"),
    ("aide", "aide"),
    ("step", "pas"),
    (OPTIONAL, "requis"),
    ("autocomplete", "remplissage"),
];

const KNOWN: [Known; 19] = [
    known("Bouton", &[GENRE], false, Content::Text("libelle")),
    known(
        "LienBouton",
        &[("to", "href"), GENRE, ("icone", "icone")],
        false,
        Content::Text("libelle"),
    ),
    known("Alerte", &[GENRE], false, Content::Text("message")),
    known("Champ", &FIELD, true, Content::None),
    known("Case", &[NOM, LIBELLE], true, Content::None),
    known("OuiNon", &[NOM, LIBELLE, FILTRE], true, Content::None),
    known(
        "Choix",
        &[
            NOM,
            LIBELLE,
            ("choix", "choix"),
            (OPTIONAL, "requis"),
            FILTRE,
        ],
        true,
        Content::None,
    ),
    known(
        "Cases",
        &[NOM, LIBELLE, ("choix", "choix")],
        true,
        Content::None,
    ),
    known(
        "Zone",
        &[NOM, LIBELLE, ("aide", "aide"), (OPTIONAL, "requis")],
        true,
        Content::None,
    ),
    known(
        "ListeDeroulante",
        &[
            NOM,
            LIBELLE,
            ("valeurs", "valeurs"),
            ("aide", "aide"),
            (OPTIONAL, "requis"),
            FILTRE,
        ],
        true,
        Content::None,
    ),
    known("Recherche", &[LIBELLE], true, Content::None),
    known("Fichier", &[NOM, LIBELLE], false, Content::None),
    known(
        "Apercu",
        &[("adresse", "adresse"), LIBELLE],
        false,
        Content::None,
    ),
    known("Icone", &[NOM], false, Content::None),
    known("Image", &[("adresse", "adresse")], false, Content::None),
    known(
        "Pagination",
        &[("etendue", "etendue")],
        false,
        Content::None,
    ),
    known("Carte", &[TITRE], false, Content::Elements),
    known(
        "Tableau",
        &[("legende", "legende")],
        false,
        Content::Elements,
    ),
    known(
        "EtatVide",
        &[TITRE, ("message", "message")],
        false,
        Content::Elements,
    ),
];

pub(crate) fn is_component(name: &str) -> bool {
    name.starts_with(|first: char| first.is_ascii_uppercase())
}

/// `EtatVide` devient `etat_vide`.
fn snake(name: &str) -> String {
    let mut output = String::new();
    for letter in name.chars() {
        if letter.is_ascii_uppercase() && !output.is_empty() {
            output.push('_');
        }
        output.push(if letter == '-' {
            '_'
        } else {
            letter.to_ascii_lowercase()
        });
    }
    output
}

/// Appel de la macro, et `true` si les éléments contenus sont à écrire ensuite.
pub(crate) fn call(element: &Element<'_>, attributes: &[&Attribute<'_>]) -> Result<(String, bool)> {
    let name = element.name.text;
    let known = KNOWN.iter().find(|known| known.name == name);
    let mut arguments = Vec::new();
    if known.is_some_and(|known| known.has_form) {
        arguments.push("form=form".to_owned());
    }
    for attribute in attributes {
        let (property, value) = property(attribute)?;
        let parameter = match known {
            None => snake(property),
            Some(known) => match known.properties.iter().find(|(name, _)| *name == property) {
                Some((_, parameter)) => (*parameter).to_owned(),
                None => return refuse(attribute.name.offset, unknown(known, property)),
            },
        };
        let is_opposite = known.is_some() && property == OPTIONAL;
        let value = if is_opposite {
            format!("!({value})")
        } else {
            value
        };
        arguments.push(format!("{parameter}={value}"));
    }
    let has_elements = match known.map(|known| &known.content) {
        Some(Content::Text(parameter)) => {
            arguments.push(format!("{parameter}={}", text(element)?));
            false
        }
        Some(Content::None) if !is_blank(&element.children) => {
            return refuse(
                element.name.offset,
                format!("<{name}> n'accepte aucun contenu"),
            );
        }
        Some(Content::None) => false,
        Some(Content::Elements) | None => true,
    };
    let (name, arguments) = (snake(name), arguments.join(", "));
    Ok((
        format!("{{% call ui::{name}({arguments}) %}}"),
        has_elements,
    ))
}

fn unknown(known: &Known, property: &str) -> String {
    let names: Vec<_> = known.properties.iter().map(|(name, _)| *name).collect();
    let (name, names) = (known.name, names.join(", "));
    format!("<{name}> n'a pas de propriété {property}. Propriétés acceptées : {names}")
}

/// Nom et valeur d'une propriété, fixe ou calculée.
fn property<'a>(attribute: &Attribute<'a>) -> Result<(&'a str, String)> {
    let name = attribute.name.text;
    let dynamic = name
        .strip_prefix("v-bind:")
        .or_else(|| name.strip_prefix(':'));
    match (dynamic, attribute.value) {
        (Some(name), Some(value)) => Ok((name, format!("({})", expression::argument(value)?))),
        (Some(name), None) => refuse(attribute.name.offset, format!("la valeur de {name} manque")),
        (None, None) => Ok((name, "true".to_owned())),
        (None, Some(value)) => {
            crate::render::refuse_value(value)?;
            Ok((name, literal(&expression::decode(value)?)))
        }
    }
}

pub(crate) fn is_blank(nodes: &[Node<'_>]) -> bool {
    nodes.iter().all(|node| match node {
        Node::Text(text) => text.trim().is_empty(),
        Node::Comment(_) => true,
        Node::Value(_) | Node::Element(_) => false,
    })
}

/// Assemble un contenu fait de texte et de valeurs. La macro protège le résultat.
fn text(element: &Element<'_>) -> Result<String> {
    let mut parts = Vec::new();
    for node in &element.children {
        match node {
            Node::Comment(_) => {}
            Node::Value(value) => parts.push(format!("({})", expression::argument(*value)?)),
            Node::Text(text) => {
                let text = Source {
                    text: &spaced(text),
                    offset: element.name.offset,
                };
                let decoded = expression::decode(text);
                // Les espaces retirés faussent la position : l'erreur désigne le composant.
                let decoded = decoded.map_err(|problem| Problem {
                    offset: element.name.offset,
                    ..problem
                })?;
                parts.push(literal(&decoded));
            }
            Node::Element(child) => {
                let (name, child) = (element.name.text, child.name);
                let message = format!("<{name}> accepte seulement du texte, sans <{}>", child.text);
                return refuse(child.offset, message);
            }
        }
    }
    trim_edges(&mut parts);
    if parts.is_empty() {
        return refuse(
            element.name.offset,
            format!("le texte de <{}> manque", element.name.text),
        );
    }
    Ok(parts.join(" ~ "))
}

/// Réduit les espaces à un seul, comme le fait un navigateur.
fn spaced(text: &str) -> String {
    let is_edge = |found: bool| if found { " " } else { "" };
    let words: Vec<_> = text.split_whitespace().collect();
    if words.is_empty() {
        return " ".to_owned();
    }
    let start = is_edge(text.starts_with(char::is_whitespace));
    let end = is_edge(text.ends_with(char::is_whitespace));
    format!("{start}{}{end}", words.join(" "))
}

/// Retire les espaces du bord, puis les textes devenus vides.
fn trim_edges(parts: &mut Vec<String>) {
    if let Some(first) = parts.first_mut().filter(|part| part.starts_with("\" ")) {
        first.remove(1);
    }
    if let Some(last) = parts.last_mut().filter(|part| part.ends_with(" \"")) {
        last.remove(last.len() - 2);
    }
    parts.retain(|part| part != "\"\"");
}
