//! Lecture d'un gabarit. Les noms gardent leurs majuscules et chaque élément sa position.

use crate::error::{Result, refuse};

#[derive(Debug)]
pub(crate) enum Node<'a> {
    /// Texte recopié tel quel.
    Text(&'a str),
    /// Contenu de `{{ }}`.
    Value(Source<'a>),
    /// Seuls ses sauts de ligne sont gardés.
    Comment(&'a str),
    Element(Element<'a>),
}

/// Texte avec sa position dans le fichier.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Source<'a> {
    pub text: &'a str,
    pub offset: usize,
}

#[derive(Debug)]
pub(crate) struct Attribute<'a> {
    pub name: Source<'a>,
    pub value: Option<Source<'a>>,
}

#[derive(Debug)]
pub(crate) struct Element<'a> {
    pub name: Source<'a>,
    pub attributes: Vec<Attribute<'a>>,
    pub children: Vec<Node<'a>>,
    /// Sauts de ligne dans la balise, pour garder le numéro des lignes suivantes.
    pub lines: usize,
}

const VOID: [&str; 13] = [
    "area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "source", "track",
    "wbr",
];

pub(crate) fn is_void(name: &str) -> bool {
    VOID.contains(&name)
}

pub(crate) fn parse(text: &str) -> Result<Vec<Node<'_>>> {
    let mut parser = Parser { text, offset: 0 };
    parser.nodes(None)
}

struct Parser<'a> {
    text: &'a str,
    offset: usize,
}

impl<'a> Parser<'a> {
    fn rest(&self) -> &'a str {
        &self.text[self.offset..]
    }

    fn take(&mut self, length: usize) -> Source<'a> {
        let offset = self.offset;
        self.offset += length;
        Source {
            text: &self.text[offset..self.offset],
            offset,
        }
    }

    fn take_while(&mut self, accept: impl Fn(char) -> bool) -> Source<'a> {
        let rest = self.rest();
        let length = rest.find(|c| !accept(c)).unwrap_or(rest.len());
        self.take(length)
    }

    /// Lit jusqu'à `end`, qui est passé.
    fn until(&mut self, start: usize, end: &str, missing: &str) -> Result<Source<'a>> {
        let Some(length) = self.rest().find(end) else {
            return refuse(start, missing);
        };
        let found = self.take(length);
        self.offset += end.len();
        Ok(found)
    }

    /// Lit les éléments jusqu'à la balise de fin de `parent`.
    fn nodes(&mut self, parent: Option<Source<'a>>) -> Result<Vec<Node<'a>>> {
        let mut nodes = Vec::new();
        loop {
            let (start, rest) = (self.offset, self.rest());
            if rest.is_empty() {
                return match parent {
                    Some(name) => refuse(name.offset, format!("<{}> n'est pas fermée", name.text)),
                    None => Ok(nodes),
                };
            }
            if rest.starts_with("</") {
                self.close(parent)?;
                return Ok(nodes);
            }
            nodes.push(if rest.starts_with("{{") {
                self.offset += 2;
                Node::Value(self.until(start, "}}", "{{ n'est pas fermé")?)
            } else if rest.starts_with("<!--") {
                self.offset += 4;
                Node::Comment(self.until(start, "-->", "<!-- n'est pas fermé")?.text)
            } else if starts_tag(rest) {
                Node::Element(self.element()?)
            } else {
                Node::Text(self.plain()?)
            });
        }
    }

    fn close(&mut self, parent: Option<Source<'a>>) -> Result<()> {
        let start = self.offset;
        self.offset += 2;
        let name = self.take_while(is_name).text;
        self.take_while(char::is_whitespace);
        if self.take_while(|c| c == '>').text != ">" {
            return refuse(start, format!("</{name}> est mal écrite"));
        }
        match parent {
            Some(parent) if parent.text == name => Ok(()),
            Some(parent) => {
                let expected = parent.text;
                refuse(
                    start,
                    format!("</{name}> ferme <{expected}>, écrire </{expected}>"),
                )
            }
            None => refuse(start, format!("</{name}> ne ferme aucune balise")),
        }
    }

    fn plain(&mut self) -> Result<&'a str> {
        let rest = self.rest();
        let is_end = |index: usize| {
            let rest = &rest[index..];
            index > 0 && (rest.starts_with("{{") || rest.starts_with("</") || starts_tag(rest))
        };
        let mut starts = rest.match_indices(['{', '<']).map(|(index, _)| index);
        let length = starts.find(|index| is_end(*index)).unwrap_or(rest.len());
        let found = self.take(length);
        refuse_askama(found)?;
        Ok(found.text)
    }

    fn element(&mut self) -> Result<Element<'a>> {
        let start = self.offset;
        self.offset += 1;
        let name = self.take_while(is_name);
        if name.text.is_empty() {
            return refuse(
                start,
                "seuls les éléments et les commentaires <!-- --> sont acceptés",
            );
        }
        let mut attributes: Vec<Attribute<'_>> = Vec::new();
        let is_closed = loop {
            self.take_while(char::is_whitespace);
            let rest = self.rest();
            if rest.starts_with("/>") {
                self.offset += 2;
                break true;
            }
            if rest.starts_with('>') {
                self.offset += 1;
                break is_void(name.text);
            }
            let attribute = self.attribute(name)?;
            if attributes
                .iter()
                .any(|a| a.name.text == attribute.name.text)
            {
                let message = format!("{} est écrit deux fois", attribute.name.text);
                return refuse(attribute.name.offset, message);
            }
            attributes.push(attribute);
        };
        let lines = self.text[start..self.offset].matches('\n').count();
        let children = if is_closed {
            Vec::new()
        } else {
            self.nodes(Some(name))?
        };
        Ok(Element {
            name,
            attributes,
            children,
            lines,
        })
    }

    fn attribute(&mut self, element: Source<'a>) -> Result<Attribute<'a>> {
        let is_attribute = |c: char| !c.is_whitespace() && !"\"'<>/={}".contains(c);
        let name = self.take_while(is_attribute);
        if name.text.is_empty() {
            return refuse(
                self.offset,
                format!("la balise <{}> est mal écrite", element.text),
            );
        }
        self.take_while(char::is_whitespace);
        if !self.rest().starts_with('=') {
            return Ok(Attribute { name, value: None });
        }
        self.offset += 1;
        self.take_while(char::is_whitespace);
        let start = self.offset;
        let quote = match self.rest().chars().next() {
            Some('"') => "\"",
            Some('\'') => "'",
            _ => {
                return refuse(
                    start,
                    format!("mettre la valeur de {} entre guillemets", name.text),
                );
            }
        };
        self.offset += 1;
        let value = self.until(start, quote, "ces guillemets ne sont pas fermés")?;
        Ok(Attribute {
            name,
            value: Some(value),
        })
    }
}

/// Refuse la syntaxe d'Askama : elle échapperait aux contrôles faits ici.
pub(crate) fn refuse_askama(source: Source<'_>) -> Result<()> {
    let found = ["{%", "{#"]
        .iter()
        .filter_map(|mark| source.text.find(mark))
        .min();
    match found {
        Some(index) => refuse(
            source.offset + index,
            "la syntaxe {% %} ou {# #} n'est pas acceptée ici : employer v-if, v-for ou <!-- -->",
        ),
        None => Ok(()),
    }
}

fn is_name(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '-' || c == '_'
}

fn starts_tag(text: &str) -> bool {
    let mut letters = text.chars();
    letters.next() == Some('<')
        && letters
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic() || c == '!')
}
