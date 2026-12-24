//! Déplacement du trait d'un stockage vers la couche qui en a besoin.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;
use std::path::Path;

use imbolo_arch::Violation;
use quote::ToTokens;
use syn::spanned::Spanned;
use syn::{Item, ItemTrait, UseTree};

use crate::{PlanError, rewrite};

/// Deux fichiers concernés, dans leur nouvelle forme.
pub(super) struct Move<'a> {
    /// Fichier du stockage, tel que le développeur le connaît.
    pub origin: &'a Path,
    pub storage: &'a mut String,
    pub service: &'a mut String,
    /// Chemin du fichier qui reçoit le trait, par exemple `crate::application::produit`.
    pub home: String,
}

impl Move<'_> {
    pub fn apply(self, name: &str) -> Result<(), PlanError> {
        let storage = rewrite::parse(self.origin, self.storage)?;
        let service = rewrite::parse(self.origin, self.service)?;
        let Some(item) = find(&storage, name) else {
            return Ok(());
        };
        let text = self.storage[item.span().byte_range()].to_owned();
        let missing = self.missing_imports(&storage, &service, item)?;

        let own = format!("{}::{name}", self.home);
        let mut edits: Vec<_> = service
            .items
            .iter()
            .filter(|item| matches!(item, Item::Use(_)) && imports_only(item, &own))
            .map(|item| {
                (
                    whole_line(self.service, item.span().byte_range()),
                    String::new(),
                )
            })
            .collect();
        let after_imports = end_of_imports(&service);
        let imports: String = missing.iter().map(|import| format!("\n{import}")).collect();
        edits.push((
            after_imports..after_imports,
            format!("{imports}\n\n{text}\n"),
        ));
        *self.service = merge(self.service, edits);

        let imports = end_of_imports(&storage);
        let edits = vec![
            (
                whole_line(self.storage, item.span().byte_range()),
                String::new(),
            ),
            (imports..imports, format!("\nuse {own};")),
        ];
        *self.storage = rewrite::replace(self.storage, edits);
        Ok(())
    }

    /// Imports à ajouter pour que le trait garde le même sens dans son nouveau fichier.
    fn missing_imports(
        &self,
        storage: &syn::File,
        service: &syn::File,
        item: &ItemTrait,
    ) -> Result<Vec<String>, PlanError> {
        let used = rewrite::identifiers(&syn::File {
            shebang: None,
            attrs: Vec::new(),
            items: vec![Item::Trait(item.clone())],
        });
        let (from, to) = (imports(storage), imports(service));
        let (local, taken) = (definitions(storage), definitions(service));
        let mut missing = Vec::new();
        let blocked = |message: String| {
            PlanError::Blocked(vec![Violation {
                file: self.origin.to_owned(),
                line: item.ident.span().start().line,
                message,
            }])
        };
        for name in used.iter().filter(|name| item.ident != **name) {
            if local.contains(name) {
                return Err(blocked(format!(
                    "le trait {} utilise {name}, défini dans le stockage ; le déplacer dans models",
                    item.ident
                )));
            }
            let Some(path) = from.get(name) else { continue };
            let is_home = *path == format!("{}::{name}", self.home);
            let is_present = to.get(name) == Some(path) || is_home;
            if !is_present && (to.contains_key(name) || taken.contains(name)) {
                return Err(blocked(format!(
                    "{name} désigne autre chose dans le service qui utilise {}",
                    item.ident
                )));
            }
            if !is_present {
                let is_renamed = path.rsplit("::").next() != Some(name);
                let alias = if is_renamed {
                    format!(" as {name}")
                } else {
                    String::new()
                };
                missing.push(format!("use {path}{alias};"));
            }
        }
        Ok(missing)
    }
}

pub(super) fn find<'a>(syntax: &'a syn::File, name: &str) -> Option<&'a ItemTrait> {
    syntax.items.iter().find_map(|item| match item {
        Item::Trait(item) if item.ident == name => Some(item),
        _ => None,
    })
}

/// Applique des corrections dont l'une peut toucher la fin de l'autre.
fn merge(text: &str, mut edits: Vec<(Range<usize>, String)>) -> String {
    if let Some((insertion, _)) = edits.last().cloned() {
        for (range, _) in &mut edits {
            if range.start < range.end && range.contains(&insertion.start) {
                range.end = insertion.start;
            }
        }
    }
    rewrite::replace(text, edits)
}

/// Étend une position jusqu'au début de la ligne suivante.
fn whole_line(text: &str, range: Range<usize>) -> Range<usize> {
    let end = text[range.end..]
        .find('\n')
        .map_or(text.len(), |length| range.end + length + 1);
    let is_alone = text[range.end..end].trim().is_empty();
    range.start..if is_alone { end } else { range.end }
}

/// Fin du dernier import, ou de l'en-tête du fichier.
fn end_of_imports(syntax: &syn::File) -> usize {
    let header = syntax
        .attrs
        .iter()
        .map(|attribute| attribute.span().byte_range().end);
    let imports = syntax.items.iter().filter_map(|item| match item {
        Item::Use(item) => Some(item.span().byte_range().end),
        _ => None,
    });
    header.chain(imports).max().unwrap_or_default()
}

fn imports_only(item: &Item, path: &str) -> bool {
    let Item::Use(item) = item else { return false };
    let mut found = BTreeMap::new();
    collect(&item.tree, "", &mut found);
    found.len() == 1 && found.values().all(|found| found == path)
}

/// Noms importés en tête de fichier, avec leur chemin complet.
fn imports(syntax: &syn::File) -> BTreeMap<String, String> {
    let mut found = BTreeMap::new();
    for item in &syntax.items {
        if let Item::Use(item) = item {
            collect(&item.tree, "", &mut found);
        }
    }
    found
}

fn collect(tree: &UseTree, prefix: &str, found: &mut BTreeMap<String, String>) {
    let mut add = |name: String, last: &syn::Ident| {
        let path = if last == "self" {
            prefix.trim_end_matches("::").to_owned()
        } else {
            format!("{prefix}{last}")
        };
        let name = if name == "self" {
            path.rsplit("::").next().unwrap_or_default().to_owned()
        } else {
            name
        };
        found.insert(name, path);
    };
    match tree {
        UseTree::Name(leaf) => add(leaf.ident.to_string(), &leaf.ident),
        UseTree::Rename(leaf) => add(leaf.rename.to_string(), &leaf.ident),
        UseTree::Path(path) => collect(&path.tree, &format!("{prefix}{}::", path.ident), found),
        UseTree::Group(group) => {
            for tree in &group.items {
                collect(tree, prefix, found);
            }
        }
        UseTree::Glob(_) => {}
    }
}

/// Noms définis en tête de fichier.
fn definitions(syntax: &syn::File) -> BTreeSet<String> {
    let name = |item: &Item| match item {
        Item::Const(item) => Some(item.ident.to_string()),
        Item::Enum(item) => Some(item.ident.to_string()),
        Item::Static(item) => Some(item.ident.to_string()),
        Item::Struct(item) => Some(item.ident.to_string()),
        Item::Trait(item) => Some(item.ident.to_string()),
        Item::Type(item) => Some(item.ident.to_string()),
        _ => None,
    };
    syntax.items.iter().filter_map(name).collect()
}

/// Indique si un trait est utilisable hors de son fichier.
pub(super) fn is_public(item: &ItemTrait) -> bool {
    !item.vis.to_token_stream().is_empty()
}
