//! Corrections ciblées du code écrit à la main.
//!
//! Seuls les caractères concernés sont remplacés, à leur position exacte. Le
//! reste du fichier, commentaires compris, n'est jamais réécrit.

use std::collections::BTreeSet;
use std::ops::Range;
use std::path::Path;

use fw_arch::Violation;
use proc_macro2::{TokenStream, TokenTree};
use quote::ToTokens;
use syn::spanned::Spanned;
use syn::visit::{self, Visit};
use syn::{Item, ItemMod, ItemUse, UseTree, Visibility};

use crate::PlanError;

pub(crate) fn parse(path: &Path, text: &str) -> Result<syn::File, PlanError> {
    syn::parse_file(text).map_err(|error| {
        PlanError::Blocked(vec![Violation {
            file: path.to_owned(),
            line: error.span().start().line,
            message: format!("syntaxe invalide : {error}"),
        }])
    })
}

/// Remplace des portions de texte qui ne se chevauchent pas.
pub(crate) fn replace(text: &str, mut edits: Vec<(Range<usize>, String)>) -> String {
    edits.sort_by_key(|(range, _)| std::cmp::Reverse(range.start));
    let mut text = text.to_owned();
    for (range, new) in edits {
        text.replace_range(range, &new);
    }
    text
}

/// Met en forme le nouveau texte, seulement si l'ancien suivait déjà la mise en forme commune.
pub(crate) fn keep_format(root: &Path, before: &str, after: String) -> Result<String, PlanError> {
    let was_formatted = fw_codegen::format_rust(root, before)? == before;
    if was_formatted {
        Ok(fw_codegen::format_rust(root, &after)?)
    } else {
        Ok(after)
    }
}

/// Fait passer les `use module::contract` par la crate du contrat.
///
/// Rend aussi les modules concernés. Les autres formes restent telles quelles :
/// le contrôle des règles les signale ensuite.
pub(crate) fn contract_imports(
    syntax: &syn::File,
    text: &str,
    moved: &BTreeSet<String>,
) -> (String, BTreeSet<String>) {
    let mut imports = Imports {
        moved,
        edits: Vec::new(),
        used: BTreeSet::new(),
    };
    imports.visit_file(syntax);
    (replace(text, imports.edits), imports.used)
}

struct Imports<'a> {
    moved: &'a BTreeSet<String>,
    edits: Vec<(Range<usize>, String)>,
    used: BTreeSet<String>,
}

impl<'ast> Visit<'ast> for Imports<'_> {
    fn visit_item_use(&mut self, item: &'ast ItemUse) {
        let UseTree::Path(path) = &item.tree else {
            return;
        };
        let module = path.ident.to_string();
        let (contract, suffix) = match &*path.tree {
            UseTree::Path(next) => (&next.ident, ""),
            UseTree::Rename(next) => (&next.ident, ""),
            UseTree::Name(next) => (&next.ident, " as contract"),
            UseTree::Glob(_) | UseTree::Group(_) => return,
        };
        if contract == "contract" && self.moved.contains(&module) {
            let range = path.ident.span().byte_range().start..contract.span().byte_range().end;
            self.edits
                .push((range, format!("{module}_contract{suffix}")));
            self.used.insert(module);
        }
    }
}

/// Remplace `mod contract;` par la crate du contrat. Les chemins `crate::contract` restent valides.
pub(crate) fn import_own_contract(
    path: &Path,
    syntax: &syn::File,
    text: &str,
    module: &str,
) -> Result<String, PlanError> {
    let declaration = syntax.items.iter().find_map(|item| match item {
        Item::Mod(item) if item.ident == "contract" => Some(item),
        _ => None,
    });
    let blocked = |line, message: &str| {
        PlanError::Blocked(vec![Violation {
            file: path.to_owned(),
            line,
            message: message.to_owned(),
        }])
    };
    let Some(item) = declaration else {
        return Err(blocked(1, "la ligne « pub mod contract; » est absente"));
    };
    let is_simple = item.content.is_none() && item.attrs.iter().all(|a| a.path().is_ident("doc"));
    if !is_simple {
        let line = item.span().start().line;
        return Err(blocked(line, "écrire « pub mod contract; » sans attribut"));
    }
    let start = match &item.vis {
        Visibility::Inherited => item.mod_token.span().byte_range().start,
        visibility => visibility.span().byte_range().start,
    };
    let end = item.semi.span().byte_range().end;
    let import = format!("use {module}_contract as contract;");
    Ok(replace(text, vec![(start..end, import)]))
}

/// Ce qui empêche un contrat de quitter son module.
pub(crate) fn contract_blockers(path: &Path, syntax: &syn::File) -> Vec<Violation> {
    let mut blockers = Blockers {
        depth: 0,
        found: Vec::new(),
    };
    blockers.tokens(syntax.to_token_stream());
    blockers.visit_file(syntax);
    let mut violations: Vec<_> = blockers
        .found
        .into_iter()
        .map(|(line, message)| Violation {
            file: path.to_owned(),
            line,
            message: message.to_owned(),
        })
        .collect();
    violations.sort();
    violations.dedup();
    violations
}

struct Blockers {
    depth: usize,
    found: Vec<(usize, &'static str)>,
}

impl Blockers {
    fn tokens(&mut self, tokens: TokenStream) {
        for token in tokens {
            match token {
                TokenTree::Group(group) => self.tokens(group.stream()),
                TokenTree::Ident(ident) if ident == "crate" => self.found.push((
                    ident.span().start().line,
                    "le contrat dépend du reste de son module (crate)",
                )),
                _ => {}
            }
        }
    }
}

impl<'ast> Visit<'ast> for Blockers {
    fn visit_item_mod(&mut self, item: &'ast ItemMod) {
        if item.content.is_none() {
            let line = item.ident.span().start().line;
            self.found
                .push((line, "le contrat doit tenir dans un seul fichier"));
        }
        self.depth += 1;
        visit::visit_item_mod(self, item);
        self.depth -= 1;
    }

    fn visit_visibility(&mut self, visibility: &'ast Visibility) {
        if let Visibility::Restricted(restricted) = visibility {
            let line = restricted.pub_token.span().start().line;
            self.found.push((
                line,
                "un élément réservé au module ne sera plus visible après la séparation",
            ));
        }
    }

    fn visit_ident(&mut self, ident: &'ast syn::Ident) {
        if ident == "super" && self.depth == 0 {
            self.found.push((
                ident.span().start().line,
                "le contrat dépend du reste de son module (super)",
            ));
        }
    }
}

/// Noms présents dans un fichier, macros comprises.
///
/// Dans `crate::models::Article`, seul `crate` compte : les autres noms n'ont besoin d'aucun import.
pub(crate) fn identifiers(syntax: &syn::File) -> BTreeSet<String> {
    fn collect(tokens: TokenStream, names: &mut BTreeSet<String>) {
        let mut colons = 0;
        for token in tokens {
            let is_after_path = colons == 2;
            colons = match &token {
                TokenTree::Punct(mark) if mark.as_char() == ':' => colons + 1,
                _ => 0,
            };
            match token {
                TokenTree::Group(group) => collect(group.stream(), names),
                TokenTree::Ident(ident) if !is_after_path => {
                    names.insert(ident.to_string());
                }
                _ => {}
            }
        }
    }
    let mut names = BTreeSet::new();
    collect(syntax.to_token_stream(), &mut names);
    names
}
