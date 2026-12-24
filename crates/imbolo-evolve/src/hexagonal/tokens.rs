//! Vue à plat d'un fichier, groupes et macros compris.

use std::ops::Range;

use proc_macro2::{Delimiter, Span, TokenStream, TokenTree};

/// Élément du fichier, à sa position exacte.
pub(super) struct Token {
    pub text: String,
    pub range: Range<usize>,
    pub line: usize,
}

pub(super) fn flatten(tokens: TokenStream) -> Vec<Token> {
    let mut flat = Vec::new();
    collect(tokens, &mut flat);
    flat
}

fn collect(tokens: TokenStream, flat: &mut Vec<Token>) {
    for token in tokens {
        match token {
            TokenTree::Ident(ident) => push(flat, &ident.to_string(), ident.span()),
            TokenTree::Punct(punct) => push(flat, &punct.as_char().to_string(), punct.span()),
            TokenTree::Literal(literal) => push(flat, "", literal.span()),
            TokenTree::Group(group) => {
                let (open, close) = match group.delimiter() {
                    Delimiter::Brace => ("{", "}"),
                    Delimiter::Parenthesis => ("(", ")"),
                    Delimiter::Bracket => ("[", "]"),
                    Delimiter::None => ("", ""),
                };
                push(flat, open, group.span_open());
                collect(group.stream(), flat);
                push(flat, close, group.span_close());
            }
        }
    }
}

fn push(flat: &mut Vec<Token>, text: &str, span: Span) {
    let range = span.byte_range();
    if let Some(last) = flat.last_mut()
        && text == ":"
        && last.text == ":"
        && last.range.end == range.start
    {
        // Deux caractères forment le séparateur d'un chemin.
        last.text.push(':');
        last.range.end = range.end;
        return;
    }
    flat.push(Token {
        text: text.to_owned(),
        range,
        line: span.start().line,
    });
}
