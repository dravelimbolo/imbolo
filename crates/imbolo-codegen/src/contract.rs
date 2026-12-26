//! Lecture du contrat d'un module.

use std::path::{Path, PathBuf};

use quote::ToTokens;
use syn::{
    FnArg, GenericArgument, Item, ItemTrait, Pat, PathArguments, ReturnType, TraitItem, Type,
    Visibility,
};

use crate::{CodegenError, ledger};

/// Trait offert aux autres modules.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Contract {
    /// Nom du trait.
    pub name: String,
    /// Opérations, dans l'ordre du fichier.
    pub operations: Vec<Operation>,
}

/// Opération qu'un autre processus peut appeler.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Operation {
    /// Nom de la fonction.
    pub name: String,
    /// Noms et types des paramètres.
    pub parameters: Vec<(String, String)>,
    /// Type rendu en cas de succès.
    pub output: String,
}

impl Contract {
    /// Vrai si le module des comptes reçoit les actions du journal.
    #[must_use]
    pub fn has_journal(&self) -> bool {
        self.operations
            .iter()
            .any(|operation| operation.name == "note")
    }

    /// Lit `contracts/<module>/src/lib.rs`, ou le contrat gardé dans le module d'un monolithe.
    ///
    /// # Errors
    ///
    /// Renvoie une erreur si le contrat est absent, ambigu ou impossible à transporter.
    pub fn load(root: &Path, module: &str) -> Result<Self, CodegenError> {
        let separate = PathBuf::from(format!("contracts/{module}/src/lib.rs"));
        let inside = internal_path(module);
        let path = if !root.join(&separate).is_file() && root.join(&inside).is_file() {
            inside
        } else {
            separate
        };
        let syntax = parse(root, &path)?;
        let mut traits = syntax.items.iter().filter_map(|item| match item {
            Item::Trait(item) if matches!(item.vis, Visibility::Public(_)) => Some(item),
            _ => None,
        });
        let unsupported = |message| CodegenError::Unsupported {
            path: path.clone(),
            message,
        };
        let (Some(item), None) = (traits.next(), traits.next()) else {
            return Err(unsupported(
                "un contrat doit contenir exactement un trait public".to_owned(),
            ));
        };
        read_trait(item).map_err(unsupported)
    }
}

/// Contrat gardé dans son module, permis dans un monolithe.
#[must_use]
pub fn internal_path(module: &str) -> PathBuf {
    PathBuf::from(format!("modules/{module}/src/contract.rs"))
}

pub(crate) fn parse(root: &Path, path: &Path) -> Result<syn::File, CodegenError> {
    let unsupported = |message| CodegenError::Unsupported {
        path: path.to_owned(),
        message,
    };
    let content = ledger::read(root, path)?;
    let content = content.ok_or_else(|| unsupported("fichier introuvable".to_owned()))?;
    syn::parse_file(&String::from_utf8_lossy(&content)).map_err(|e| unsupported(e.to_string()))
}

fn read_trait(item: &ItemTrait) -> Result<Contract, String> {
    if !item.generics.params.is_empty() {
        return Err(format!(
            "le trait {} ne peut pas être générique",
            item.ident
        ));
    }
    let operations = item
        .items
        .iter()
        .map(read_operation)
        .collect::<Result<_, _>>()?;
    Ok(Contract {
        name: item.ident.to_string(),
        operations,
    })
}

fn read_operation(item: &TraitItem) -> Result<Operation, String> {
    let TraitItem::Fn(function) = item else {
        return Err("un contrat ne contient que des fonctions".to_owned());
    };
    let signature = &function.sig;
    let name = signature.ident.to_string();
    let refuse = |reason: &str| Err(format!("{name} : {reason}"));
    if signature.asyncness.is_none() || !signature.generics.params.is_empty() {
        return refuse("la fonction doit être async et sans paramètre générique");
    }
    let mut inputs = signature.inputs.iter();
    match inputs.next() {
        Some(FnArg::Receiver(this)) if this.reference.is_some() && this.mutability.is_none() => {}
        _ => return refuse("le premier paramètre doit être &self"),
    }
    let mut parameters = Vec::new();
    for input in inputs {
        let Some(parameter) = read_parameter(input) else {
            return refuse("chaque paramètre doit avoir un nom simple et un type sans référence");
        };
        parameters.push(parameter);
    }
    match read_output(&signature.output) {
        Some(output) => Ok(Operation {
            name,
            parameters,
            output,
        }),
        None => refuse("le résultat doit être imbolo_runtime::Result<T>, sans référence"),
    }
}

fn read_parameter(input: &FnArg) -> Option<(String, String)> {
    let FnArg::Typed(input) = input else {
        return None;
    };
    let Pat::Ident(name) = &*input.pat else {
        return None;
    };
    Some((name.ident.to_string(), owned(&input.ty)?))
}

fn read_output(output: &ReturnType) -> Option<String> {
    let ReturnType::Type(_, output) = output else {
        return None;
    };
    let Type::Path(path) = &**output else {
        return None;
    };
    let last = path
        .path
        .segments
        .last()
        .filter(|segment| segment.ident == "Result")?;
    let PathArguments::AngleBracketed(arguments) = &last.arguments else {
        return None;
    };
    match arguments.args.first() {
        Some(GenericArgument::Type(success)) if arguments.args.len() == 1 => owned(success),
        _ => None,
    }
}

/// Texte d'un type transportable, ou `None` s'il emprunte ou dépend d'un trait.
fn owned(ty: &Type) -> Option<String> {
    let text = ty.to_token_stream().to_string();
    let borrowed = text.contains(['&', '*', '\'']);
    let is_dynamic = text
        .split_whitespace()
        .any(|word| matches!(word, "dyn" | "impl" | "Self"));
    (!borrowed && !is_dynamic).then_some(text)
}
