//! Champs de la structure affichée.

use proc_macro::{Delimiter, TokenStream, TokenTree};

/// Noms des champs, ou `None` si ce n'est pas une structure à champs nommés.
pub(crate) fn names(item: &TokenStream) -> Option<Vec<String>> {
    let mut tokens = item.clone().into_iter();
    tokens.find(|token| matches!(token, TokenTree::Ident(word) if word.to_string() == "struct"))?;
    let fields = tokens.find_map(|token| match token {
        TokenTree::Group(group) if group.delimiter() == Delimiter::Brace => Some(group.stream()),
        _ => None,
    })?;
    let mut names = Vec::new();
    let mut last = None;
    // Entre chevrons, une virgule sépare des types.
    let (mut depth, mut is_type) = (0_usize, false);
    let mut previous = ' ';
    for token in fields {
        let mut letter = ' ';
        match token {
            TokenTree::Ident(word) => last = Some(word.to_string()),
            TokenTree::Punct(mark) => {
                letter = mark.as_char();
                match letter {
                    ':' if !is_type => {
                        is_type = true;
                        names.extend(
                            last.take()
                                .map(|name| name.trim_start_matches("r#").to_owned()),
                        );
                    }
                    '<' => depth += 1,
                    // La flèche `->` ne ferme rien.
                    '>' if previous != '-' => depth = depth.saturating_sub(1),
                    ',' if depth == 0 => is_type = false,
                    _ => {}
                }
            }
            TokenTree::Group(_) | TokenTree::Literal(_) => {}
        }
        previous = letter;
    }
    Some(names)
}
