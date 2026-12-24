//! Transactions qui traversent plusieurs modules.

use std::path::{Path, PathBuf};

use imbolo_manifest::{Execution, Manifest};
use syn::visit::{self, Visit};
use syn::{Expr, ExprMethodCall, Lit};

use crate::rules::Scope;
use crate::{AnalysisError, Violation, sources};

/// Transaction ouverte par `begin_shared`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SharedTransaction {
    /// Nom donné par le développeur.
    pub name: String,
    /// Module qui l'ouvre.
    pub owner: String,
    /// Autres modules qui y participent.
    pub modules: Vec<String>,
    /// Fichier, relatif à la racine.
    pub file: PathBuf,
    /// Ligne de l'appel.
    pub line: usize,
}

struct Call {
    line: usize,
    /// Nom et modules, si l'appel n'emploie que des textes littéraux.
    arguments: Option<(String, Vec<String>)>,
}

#[derive(Default)]
struct Calls(Vec<Call>);

impl<'ast> Visit<'ast> for Calls {
    fn visit_expr_method_call(&mut self, call: &'ast ExprMethodCall) {
        if call.method == "begin_shared" {
            let mut arguments = call.args.iter();
            let name = arguments.next().and_then(text);
            let modules = arguments.next().and_then(texts);
            let line = call.method.span().start().line;
            self.0.push(Call {
                line,
                arguments: name.zip(modules),
            });
        }
        visit::visit_expr_method_call(self, call);
    }
}

fn text(expression: &Expr) -> Option<String> {
    match expression {
        Expr::Lit(literal) => match &literal.lit {
            Lit::Str(value) => Some(value.value()),
            _ => None,
        },
        _ => None,
    }
}

fn texts(expression: &Expr) -> Option<Vec<String>> {
    match expression {
        Expr::Reference(reference) => texts(&reference.expr),
        Expr::Array(array) => array.elems.iter().map(text).collect(),
        _ => None,
    }
}

fn calls(root: &Path, manifest: &Manifest) -> Result<Vec<(String, PathBuf, Call)>, AnalysisError> {
    let mut found = Vec::new();
    for name in manifest.modules().keys() {
        for source in sources::load(root, &Scope::module(name, manifest).directory())? {
            let mut visitor = Calls::default();
            visitor.visit_file(&source.syntax);
            let calls = visitor.0.into_iter();
            found.extend(calls.map(|call| (name.clone(), source.path.clone(), call)));
        }
    }
    Ok(found)
}

/// Liste les transactions partagées d'un projet.
///
/// # Errors
///
/// Renvoie une erreur si un module ne peut pas être analysé.
pub fn shared_transactions(
    root: &Path,
    manifest: &Manifest,
) -> Result<Vec<SharedTransaction>, AnalysisError> {
    let transactions = calls(root, manifest)?
        .into_iter()
        .filter_map(|(owner, file, call)| {
            let (name, modules) = call.arguments?;
            Some(SharedTransaction {
                name,
                owner,
                modules,
                file,
                line: call.line,
            })
        });
    Ok(transactions.collect())
}

fn refuse(manifest: &Manifest, owner: &str, name: &str, modules: &[String]) -> Option<String> {
    let module = &manifest.modules()[owner];
    let mut others = modules.iter();
    if let Some(other) = others.find(|other| !module.depends_on.contains(other)) {
        return Some(format!(
            "la transaction « {name} » cite « {other} », absent de modules.{owner}.depend_de"
        ));
    }
    let is_service = |name: &str| manifest.modules()[name].execution == Execution::Service;
    let mut others = modules.iter().filter(|other| *other != owner);
    let distant = others.find(|other| is_service(owner) || is_service(other))?;
    (!module.transactions.contains_key(name)).then(|| {
        format!(
            "la transaction « {name} » touche « {distant} », exécuté ailleurs ; elle perd son isolation : l'accepter avec {name} = \"saga\" dans [modules.{owner}.transactions]"
        )
    })
}

pub(crate) fn check(root: &Path, manifest: &Manifest) -> Result<Vec<Violation>, AnalysisError> {
    let mut violations = Vec::new();
    for (owner, file, call) in calls(root, manifest)? {
        let message = match &call.arguments {
            None => Some(
                "begin_shared exige un nom et une liste de modules écrits en toutes lettres"
                    .to_owned(),
            ),
            Some((name, modules)) => refuse(manifest, &owner, name, modules),
        };
        violations.extend(message.map(|message| Violation {
            file,
            line: call.line,
            message,
        }));
    }
    Ok(violations)
}
