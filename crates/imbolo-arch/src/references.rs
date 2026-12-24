//! Chemins utilisés dans le code.

use std::path::Path;

use proc_macro2::{Span, TokenStream, TokenTree};
use syn::visit::{self, Visit};
use syn::{ItemMod, Macro, UseTree};

use crate::rules::Scope;
use crate::sources::{self, Source};
use crate::{AnalysisError, Violation};

pub(crate) fn check(root: &Path, scope: &Scope<'_>) -> Result<Vec<Violation>, AnalysisError> {
    let mut violations = Vec::new();
    for source in sources::load(root, &scope.directory())? {
        let mut visitor = Visitor {
            scope,
            layer: source.module_path.first().cloned().unwrap_or_default(),
            module_path: source.module_path.clone(),
            source: &source,
            violations: &mut violations,
        };
        visitor.visit_file(&source.syntax);
        let layer = source.module_path.first();
        if let Some(message) = layer.and_then(|name| scope.refuse_layer(name)) {
            violations.push(Violation {
                file: source.path.clone(),
                line: 1,
                message,
            });
        }
    }
    Ok(violations)
}

struct Visitor<'a> {
    scope: &'a Scope<'a>,
    source: &'a Source,
    layer: String,
    module_path: Vec<String>,
    violations: &'a mut Vec<Violation>,
}

impl Visitor<'_> {
    fn verify(&mut self, segments: &[String], span: Span) {
        let path = self.absolute(segments);
        if let Some(message) = self.scope.refuse_path(&self.layer, &path) {
            let line = span.start().line;
            self.violations.push(Violation {
                file: self.source.path.clone(),
                line,
                message,
            });
        }
    }

    /// Ramène `self` et `super` à un chemin partant de `crate`.
    fn absolute(&self, segments: &[String]) -> Vec<String> {
        let parents = segments.iter().filter(|s| *s == "super").count();
        let relative = segments
            .first()
            .is_some_and(|s| s == "self" || s == "super");
        if !relative {
            return segments.to_vec();
        }
        let kept = self.module_path.len().saturating_sub(parents);
        let rest = segments.iter().filter(|s| *s != "super" && *s != "self");
        let base = self.module_path[..kept].iter();
        std::iter::once("crate".to_owned())
            .chain(base.chain(rest).cloned())
            .collect()
    }

    fn use_tree(&mut self, prefix: &[String], tree: &UseTree) {
        let extend = |ident: &syn::Ident| [prefix, &[ident.to_string()]].concat();
        match tree {
            UseTree::Path(path) => self.use_tree(&extend(&path.ident), &path.tree),
            UseTree::Name(name) => self.verify(&extend(&name.ident), name.ident.span()),
            UseTree::Rename(name) => self.verify(&extend(&name.ident), name.ident.span()),
            UseTree::Glob(glob) => self.verify(prefix, glob.star_token.spans[0]),
            UseTree::Group(group) => {
                for item in &group.items {
                    self.use_tree(prefix, item);
                }
            }
        }
    }

    /// Repère les chemins `a::b` dans les arguments d'une macro.
    fn tokens(&mut self, tokens: TokenStream) {
        let mut path: Vec<String> = Vec::new();
        let mut start = Span::call_site();
        let mut colons = 0;
        for token in tokens {
            match token {
                TokenTree::Punct(punct) if punct.as_char() == ':' => colons += 1,
                TokenTree::Ident(ident) if colons == 2 && !path.is_empty() => {
                    path.push(ident.to_string());
                    colons = 0;
                }
                other => {
                    self.verify_macro_path(&path, start);
                    path.clear();
                    colons = 0;
                    match other {
                        TokenTree::Ident(ident) => {
                            start = ident.span();
                            path.push(ident.to_string());
                        }
                        TokenTree::Group(group) => self.tokens(group.stream()),
                        _ => {}
                    }
                }
            }
        }
        self.verify_macro_path(&path, start);
    }

    fn verify_macro_path(&mut self, path: &[String], span: Span) {
        if path.len() > 1 {
            self.verify(path, span);
        }
    }
}

impl<'ast> Visit<'ast> for Visitor<'_> {
    fn visit_item_use(&mut self, item: &'ast syn::ItemUse) {
        self.use_tree(&[], &item.tree);
    }

    fn visit_path(&mut self, path: &'ast syn::Path) {
        if path.segments.len() > 1 {
            let segments: Vec<_> = path.segments.iter().map(|s| s.ident.to_string()).collect();
            self.verify(&segments, path.segments[0].ident.span());
        }
        visit::visit_path(self, path);
    }

    fn visit_macro(&mut self, item: &'ast Macro) {
        self.tokens(item.tokens.clone());
        visit::visit_macro(self, item);
    }

    fn visit_item_mod(&mut self, item: &'ast ItemMod) {
        self.module_path.push(item.ident.to_string());
        visit::visit_item_mod(self, item);
        self.module_path.pop();
    }
}
