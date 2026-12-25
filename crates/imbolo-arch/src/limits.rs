//! Taille des fichiers et des fonctions, complexité des fonctions.

use std::path::{Path, PathBuf};

use imbolo_manifest::{Limits, Manifest};
use syn::spanned::Spanned;
use syn::visit::{self, Visit};
use syn::{Block, Expr, Signature};

use crate::rules::Scope;
use crate::sources::{self, Source};
use crate::{AnalysisError, Violation};

pub(crate) fn check(root: &Path, manifest: &Manifest) -> Result<Vec<Violation>, AnalysisError> {
    let mut directories = vec![PathBuf::from("app")];
    for name in manifest.modules().keys() {
        directories.push(Scope::module(name, manifest).directory());
        directories.push(Scope::contract(name, manifest).directory());
    }
    let mut violations = Vec::new();
    for directory in directories {
        if root.join(&directory).join("src").is_dir() {
            for source in sources::load(root, &directory)? {
                violations.extend(measure(root, &source, manifest.limits())?);
            }
        }
    }
    Ok(violations)
}

fn measure(root: &Path, source: &Source, limits: &Limits) -> Result<Vec<Violation>, AnalysisError> {
    let lines = sources::read(root, &source.path)?.lines().count();
    let mut functions = Functions::default();
    functions.visit_file(&source.syntax);
    let mut found = Vec::new();
    let mut refuse = |line, message| {
        found.push(Violation {
            file: source.path.clone(),
            line,
            message,
        });
    };
    if lines > limits.lines_per_file {
        refuse(
            1,
            format!(
                "fichier de {lines} lignes, limite {}",
                limits.lines_per_file
            ),
        );
    }
    for Function {
        name,
        line,
        lines,
        complexity,
    } in functions.0
    {
        if lines > limits.lines_per_function {
            refuse(
                line,
                format!(
                    "fonction {name} de {lines} lignes, limite {}",
                    limits.lines_per_function
                ),
            );
        }
        if complexity > limits.complexity {
            refuse(
                line,
                format!(
                    "fonction {name} de complexité {complexity}, limite {}",
                    limits.complexity
                ),
            );
        }
    }
    Ok(found)
}

struct Function {
    name: String,
    line: usize,
    lines: usize,
    complexity: usize,
}

#[derive(Default)]
struct Functions(Vec<Function>);

impl Functions {
    fn record(&mut self, signature: &Signature, block: &Block) {
        let mut paths = Paths(1);
        paths.visit_block(block);
        let start = signature.ident.span().start().line;
        self.0.push(Function {
            name: signature.ident.to_string(),
            line: start,
            lines: block.span().end().line - start + 1,
            complexity: paths.0,
        });
    }
}

impl<'ast> Visit<'ast> for Functions {
    fn visit_item_fn(&mut self, item: &'ast syn::ItemFn) {
        self.record(&item.sig, &item.block);
        visit::visit_item_fn(self, item);
    }

    fn visit_impl_item_fn(&mut self, item: &'ast syn::ImplItemFn) {
        self.record(&item.sig, &item.block);
        visit::visit_impl_item_fn(self, item);
    }

    fn visit_trait_item_fn(&mut self, item: &'ast syn::TraitItemFn) {
        if let Some(block) = &item.default {
            self.record(&item.sig, block);
        }
        visit::visit_trait_item_fn(self, item);
    }
}

/// Une correspondance entre des noms, comme `Sort::Name => Column::Name`, se lit comme un
/// tableau : le nombre de lignes ne la rend pas plus difficile.
fn is_table(item: &syn::ExprMatch) -> bool {
    item.arms.iter().all(|arm| {
        let is_value = matches!(*arm.body, Expr::Path(_) | Expr::Lit(_));
        arm.guard.is_none() && is_value
    })
}

/// Complexité cyclomatique : un chemin, plus un par décision.
struct Paths(usize);

impl<'ast> Visit<'ast> for Paths {
    fn visit_expr(&mut self, expression: &'ast Expr) {
        self.0 += match expression {
            Expr::If(_) | Expr::While(_) | Expr::ForLoop(_) | Expr::Loop(_) => 1,
            Expr::Match(item) if is_table(item) => 1,
            Expr::Match(item) => item.arms.len().saturating_sub(1),
            Expr::Binary(item) => {
                usize::from(matches!(item.op, syn::BinOp::And(_) | syn::BinOp::Or(_)))
            }
            _ => 0,
        };
        visit::visit_expr(self, expression);
    }

    /// Une fonction interne est mesurée à part.
    fn visit_item_fn(&mut self, _: &'ast syn::ItemFn) {}
}
