//! Écriture du gabarit Askama.

use crate::component;
use crate::error::{Result, refuse};
use crate::expression;
use crate::parse::{Attribute, Element, Node, Source, is_void, refuse_askama};

/// Présents ou absents : `disabled="false"` désactive quand même un champ.
const BOOLEAN: [&str; 14] = [
    "autofocus",
    "checked",
    "controls",
    "disabled",
    "formnovalidate",
    "hidden",
    "inert",
    "multiple",
    "novalidate",
    "open",
    "readonly",
    "required",
    "reversed",
    "selected",
];
const DIRECTIVES: [(&str, &str); 7] = [
    (
        "v-html",
        "il affiche un texte sans protection : préparer des éléments dans le gabarit",
    ),
    (
        "v-model",
        "la page n'a pas de JavaScript : employer <Champ> ou :value",
    ),
    (
        "v-on",
        "la page n'a pas de JavaScript : employer un formulaire ou un lien",
    ),
    (
        "@",
        "la page n'a pas de JavaScript : employer un formulaire ou un lien",
    ),
    ("v-show", "employer v-if"),
    ("v-text", "écrire {{ valeur }}"),
    ("v-bind", "nommer l'attribut, comme :href"),
];
const LAYOUT: &str = "Page";

/// Conditions et boucle d'un élément, séparées de ses autres attributs.
struct Directives<'e, 'a> {
    branch: Option<(Branch, &'e Attribute<'a>)>,
    repeat: Option<&'e Attribute<'a>>,
    others: Vec<&'e Attribute<'a>>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Branch {
    If,
    ElseIf,
    Else,
}

/// Traduit un fichier : un seul `<template>`, avec le plus souvent une `<Page>`.
pub(crate) fn document(nodes: &[Node<'_>]) -> Result<String> {
    let mut output = String::new();
    let mut root = None;
    for node in nodes {
        match node {
            Node::Element(element) if element.name.text == "template" && root.is_none() => {
                root = Some(element);
                if let Some(attribute) = element.attributes.first() {
                    return refuse(
                        attribute.name.offset,
                        "la balise <template> du fichier n'a pas d'attribut",
                    );
                }
                output.push_str(&"\n".repeat(element.lines));
                template(&element.children, &mut output)?;
            }
            Node::Element(element) => {
                let name = element.name.text;
                let message = format!(
                    "<{name}> n'est pas acceptée ici : un gabarit contient un seul <template>"
                );
                return refuse(element.name.offset, message);
            }
            Node::Value(value) => {
                return refuse(value.offset, "placer cette valeur dans <template>");
            }
            Node::Text(text) | Node::Comment(text) => blank(text, &mut output),
        }
    }
    match root {
        Some(_) => Ok(output),
        None => refuse(0, "placer le contenu dans <template>"),
    }
}

fn blank(text: &str, output: &mut String) {
    output.push_str(&"\n".repeat(text.matches('\n').count()));
}

fn template(nodes: &[Node<'_>], output: &mut String) -> Result<()> {
    let is_layout = |node: &&Node<'_>| matches!(node, Node::Element(e) if e.name.text == LAYOUT);
    let Some(Node::Element(page)) = nodes.iter().find(is_layout) else {
        output.insert_str(0, "{% import \"composants.html\" as ui %}");
        return children(nodes, output);
    };
    output.insert_str(
        0,
        "{% extends \"gabarits/page.html\" %}{% import \"composants.html\" as ui %}",
    );
    for node in nodes {
        match node {
            Node::Text(text) if text.trim().is_empty() => blank(text, output),
            Node::Comment(text) => blank(text, output),
            Node::Element(element) if std::ptr::eq(element, page) => layout(page, output)?,
            _ => return refuse(page.name.offset, "<Page> doit contenir toute la page"),
        }
    }
    Ok(())
}

/// Le titre vient de `titre`, de `:titre` ou de `<template #titre>`.
fn layout(page: &Element<'_>, output: &mut String) -> Result<()> {
    let is_title = |node: &&Node<'_>| matches!(node, Node::Element(element) if title(element));
    let titles: Vec<_> = page.children.iter().filter(is_title).collect();
    output.push_str("{% block titre %}");
    match (&page.attributes[..], &titles[..]) {
        ([attribute], []) => match (attribute.name.text, attribute.value) {
            ("titre", Some(value)) => {
                refuse_value(value)?;
                let text = expression::literal(&expression::decode(value)?);
                output.push_str(&format!("{{{{ {text} }}}}"));
            }
            (":titre", Some(value)) => {
                output.push_str(&format!("{{{{ {} }}}}", expression::attribute(value)?));
            }
            _ => {
                return refuse(
                    attribute.name.offset,
                    "<Page> accepte seulement titre ou :titre",
                );
            }
        },
        ([], [Node::Element(element)]) => children(&element.children, output)?,
        _ => {
            let message = "<Page> demande un seul titre : titre, :titre ou <template #titre>";
            return refuse(page.name.offset, message);
        }
    }
    output.push_str("{% endblock %}{% block contenu %}");
    output.push_str(&"\n".repeat(page.lines));
    let mut start = 0;
    for (index, node) in page.children.iter().enumerate() {
        if is_title(&node) {
            children(&page.children[start..index], output)?;
            start = index + 1;
        }
    }
    children(&page.children[start..], output)?;
    output.push_str("{% endblock %}");
    Ok(())
}

fn title(element: &Element<'_>) -> bool {
    let is_slot =
        |attribute: &Attribute<'_>| ["#titre", "v-slot:titre"].contains(&attribute.name.text);
    element.name.text == "template"
        && element.attributes.len() == 1
        && is_slot(&element.attributes[0])
}

fn children(nodes: &[Node<'_>], output: &mut String) -> Result<()> {
    // Une condition reste ouverte tant qu'un v-else peut suivre.
    let mut is_open = false;
    for (index, node) in nodes.iter().enumerate() {
        match node {
            Node::Text(text) => output.push_str(text),
            Node::Comment(text) => blank(text, output),
            Node::Value(value) => {
                output.push_str(&format!("{{{{ {} }}}}", expression::translate(*value)?));
                blank(value.text, output);
            }
            Node::Element(element) => {
                let found = directives(element)?;
                match found.branch {
                    Some((branch, attribute)) => {
                        condition(branch, attribute, is_open, output)?;
                        write(element, &found, output)?;
                        is_open = branch != Branch::Else && continues(&nodes[index + 1..])?;
                        if !is_open {
                            output.push_str("{% endif %}");
                        }
                    }
                    None => write(element, &found, output)?,
                }
            }
        }
    }
    Ok(())
}

fn condition(
    branch: Branch,
    attribute: &Attribute<'_>,
    is_open: bool,
    output: &mut String,
) -> Result<()> {
    let name = attribute.name;
    if branch != Branch::If && !is_open {
        return refuse(
            name.offset,
            format!("{} doit suivre un élément avec v-if", name.text),
        );
    }
    let keyword = match (branch, attribute.value) {
        (Branch::Else, None) => {
            output.push_str("{% else %}");
            return Ok(());
        }
        (Branch::Else, Some(_)) => return refuse(name.offset, "v-else n'a pas de valeur"),
        (Branch::If, _) => "if",
        (Branch::ElseIf, _) => "elif",
    };
    let Some(value) = attribute.value else {
        return refuse(name.offset, format!("la condition de {} manque", name.text));
    };
    output.push_str(&format!(
        "{{% {keyword} {} %}}",
        expression::attribute(value)?
    ));
    Ok(())
}

/// Indique si l'élément suivant est un `v-else` ou un `v-else-if`.
fn continues(nodes: &[Node<'_>]) -> Result<bool> {
    let is_ignored = |node: &&Node<'_>| component::is_blank(std::slice::from_ref(*node));
    let Some(Node::Element(next)) = nodes.iter().find(|node| !is_ignored(node)) else {
        return Ok(false);
    };
    let branch = directives(next)?.branch;
    Ok(branch.is_some_and(|(branch, _)| branch != Branch::If))
}

fn directives<'e, 'a>(element: &'e Element<'a>) -> Result<Directives<'e, 'a>> {
    let mut found = Directives {
        branch: None,
        repeat: None,
        others: Vec::new(),
    };
    for attribute in &element.attributes {
        let branch = match attribute.name.text {
            "v-if" => Branch::If,
            "v-else-if" => Branch::ElseIf,
            "v-else" => Branch::Else,
            "v-for" => {
                found.repeat = Some(attribute);
                continue;
            }
            // Vue s'en sert dans le navigateur. Une page du serveur n'en a pas besoin.
            ":key" | "v-bind:key" => continue,
            _ => {
                refuse_directive(attribute)?;
                found.others.push(attribute);
                continue;
            }
        };
        if found.branch.is_some() {
            return refuse(attribute.name.offset, "un élément n'a qu'une condition");
        }
        found.branch = Some((branch, attribute));
    }
    if let (Some(_), Some(repeat)) = (&found.branch, found.repeat) {
        let message =
            "v-for et une condition sur le même élément : placer v-for sur un <template> autour";
        return refuse(repeat.name.offset, message);
    }
    Ok(found)
}

fn refuse_directive(attribute: &Attribute<'_>) -> Result<()> {
    let Source { text: name, offset } = attribute.name;
    if name.starts_with("v-bind:") {
        return Ok(());
    }
    if let Some((_, advice)) = DIRECTIVES.iter().find(|(start, _)| name.starts_with(start)) {
        return refuse(offset, format!("{name} n'est pas accepté : {advice}"));
    }
    if name.starts_with("v-") || name.starts_with('#') {
        return refuse(
            offset,
            format!("{name} n'est pas accepté dans une page du serveur"),
        );
    }
    Ok(())
}

fn write(element: &Element<'_>, found: &Directives<'_, '_>, output: &mut String) -> Result<()> {
    if let Some(repeat) = found.repeat {
        output.push_str(&repetition(repeat)?);
    }
    let Source { text: name, offset } = element.name;
    match name {
        "template" => {
            if let Some(attribute) = found.others.first() {
                let message = "ici, <template> accepte seulement v-if, v-else-if, v-else ou v-for";
                return refuse(attribute.name.offset, message);
            }
            if found.branch.is_none() && found.repeat.is_none() {
                return refuse(
                    offset,
                    "ajouter v-if ou v-for à ce <template>, ou le retirer",
                );
            }
            output.push_str(&"\n".repeat(element.lines));
            children(&element.children, output)?;
        }
        LAYOUT => {
            return refuse(
                offset,
                "<Page> doit être placée directement dans <template>",
            );
        }
        "component" | "slot" => {
            let message =
                format!("<{name}> n'existe pas ici : écrire une macro dans composants.html");
            return refuse(offset, message);
        }
        "script" | "style" => {
            return refuse(
                offset,
                format!(
                    "<{name}> n'est pas acceptée : la page interdit le code et les styles placés dans le HTML"
                ),
            );
        }
        _ if component::is_component(name) => {
            let (call, has_elements) = component::call(element, &found.others)?;
            output.push_str(&call);
            output.push_str(&"\n".repeat(element.lines));
            if has_elements {
                children(&element.children, output)?;
            }
            output.push_str("{% endcall %}");
            if !has_elements {
                lines(&element.children, output);
            }
        }
        _ => html(element, &found.others, output)?,
    }
    if found.repeat.is_some() {
        output.push_str("{% endfor %}");
    }
    Ok(())
}

/// Sauts de ligne d'un contenu déjà écrit ailleurs.
fn lines(nodes: &[Node<'_>], output: &mut String) {
    for node in nodes {
        match node {
            Node::Text(text) | Node::Comment(text) => blank(text, output),
            Node::Value(value) => blank(value.text, output),
            Node::Element(_) => {}
        }
    }
}

/// `produit in produits`, ou `(produit, index) in produits`.
fn repetition(attribute: &Attribute<'_>) -> Result<String> {
    let offset = attribute.name.offset;
    let example = "écrire v-for=\"produit in produits\" ou \"(produit, index) in produits\"";
    let Some(value) = attribute.value else {
        return refuse(offset, example);
    };
    let split = [" in ", " of "].iter().find_map(|word| {
        let (left, _) = value.text.split_once(word)?;
        Some((left, left.len() + word.len()))
    });
    let Some((names, start)) = split else {
        return refuse(value.offset, example);
    };
    let items = expression::attribute(Source {
        text: &value.text[start..],
        offset: value.offset + start,
    })?;
    let names = names.trim();
    let inner = names
        .strip_prefix('(')
        .and_then(|names| names.strip_suffix(')'));
    let names: Vec<_> = inner.unwrap_or(names).split(',').map(str::trim).collect();
    if !names.iter().all(|name| is_identifier(name)) {
        return refuse(value.offset, example);
    }
    match names[..] {
        [name] => Ok(format!("{{% for {name} in {items} %}}")),
        [name, index] => Ok(format!(
            "{{% for {name} in {items} %}}{{% let {index} = loop.index0 %}}"
        )),
        _ => refuse(value.offset, example),
    }
}

fn is_identifier(name: &str) -> bool {
    name.starts_with(|first: char| first.is_ascii_lowercase() || first == '_')
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn html(element: &Element<'_>, attributes: &[&Attribute<'_>], output: &mut String) -> Result<()> {
    let name = element.name.text;
    output.push('<');
    output.push_str(name);
    let is_dynamic_class = |a: &&&Attribute<'_>| [":class", "v-bind:class"].contains(&a.name.text);
    let class = attributes.iter().find(is_dynamic_class);
    for attribute in attributes {
        let written = attribute.name.text;
        let dynamic = written
            .strip_prefix("v-bind:")
            .or_else(|| written.strip_prefix(':'));
        match dynamic {
            // Écrite avec la partie fixe : un navigateur ignore un attribut répété.
            None if written == "class" && class.is_some() => {}
            None => fixed(attribute, output)?,
            Some("class") => {
                let fixed = attributes.iter().find(|a| a.name.text == "class");
                output.push_str(&classes(fixed.and_then(|a| a.value), attribute)?);
            }
            Some(name) => {
                let is_repeated = attributes.iter().any(|a| a.name.text == name);
                if is_repeated {
                    return refuse(
                        attribute.name.offset,
                        format!("{name} est aussi écrit sans deux-points"),
                    );
                }
                calculated(name, attribute, output)?;
            }
        }
    }
    output.push_str(&"\n".repeat(element.lines));
    output.push('>');
    if is_void(name) {
        return Ok(());
    }
    children(&element.children, output)?;
    output.push_str(&format!("</{name}>"));
    Ok(())
}

fn fixed(attribute: &Attribute<'_>, output: &mut String) -> Result<()> {
    let Source { text: name, offset } = attribute.name;
    refuse_code(name, offset)?;
    output.push(' ');
    output.push_str(name);
    if let Some(value) = attribute.value {
        refuse_value(value)?;
        let text = value.text.replace('"', "&quot;").replace('\n', " ");
        output.push_str(&format!("=\"{text}\""));
    }
    Ok(())
}

/// Un attribut qui contient du code ou des styles, que la page interdit.
fn refuse_code(name: &str, offset: usize) -> Result<()> {
    let name = name.to_ascii_lowercase();
    if name.starts_with("on") || ["style", "srcdoc"].contains(&&*name) {
        return refuse(
            offset,
            format!(
                "{name} n'est pas accepté : la page interdit le code et les styles placés dans le HTML"
            ),
        );
    }
    Ok(())
}

pub(crate) fn refuse_value(value: Source<'_>) -> Result<()> {
    refuse_askama(value)?;
    match value.text.find("{{") {
        Some(index) => refuse(
            value.offset + index,
            "{{ }} n'est pas accepté dans un attribut : écrire :attribut=\"valeur\"",
        ),
        None => Ok(()),
    }
}

fn calculated(name: &str, attribute: &Attribute<'_>, output: &mut String) -> Result<()> {
    let offset = attribute.name.offset;
    let is_plain = |c: char| c.is_ascii_alphanumeric() || c == '-';
    if name.is_empty() || !name.chars().all(is_plain) {
        return refuse(
            offset,
            format!(
                "{} n'est pas accepté : écrire :attribut=\"valeur\"",
                attribute.name.text
            ),
        );
    }
    refuse_code(name, offset)?;
    let Some(value) = attribute.value else {
        return refuse(
            offset,
            format!("la valeur de {} manque", attribute.name.text),
        );
    };
    let value = expression::attribute(value)?;
    output.push_str(&if BOOLEAN.contains(&name) {
        format!("{{% if {value} %}} {name}{{% endif %}}")
    } else {
        format!(" {name}=\"{{{{ {value} }}}}\"")
    });
    Ok(())
}

fn classes(fixed: Option<Source<'_>>, attribute: &Attribute<'_>) -> Result<String> {
    let Some(value) = attribute.value else {
        return refuse(attribute.name.offset, "la valeur de :class manque");
    };
    if value.text.trim_start().starts_with(['[', '{']) {
        let message =
            "une liste ou un objet n'est pas accepté dans :class : préparer le nom en Rust";
        return refuse(value.offset, message);
    }
    let start = match fixed {
        Some(fixed) => {
            refuse_value(fixed)?;
            format!("{} ", fixed.text.replace('"', "&quot;"))
        }
        None => String::new(),
    };
    let value = expression::attribute(value)?;
    Ok(format!(" class=\"{start}{{{{ {value} }}}}\""))
}
