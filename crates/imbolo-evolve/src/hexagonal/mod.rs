//! Passage du N-tiers à l'hexagonal.
//!
//! Les fichiers changent de dossier, les chemins suivent, et le trait de chaque
//! stockage rejoint la couche qui en a besoin.

mod paths;
mod port;
mod tokens;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use imbolo_arch::Violation;
use imbolo_manifest::Manifest;
use quote::ToTokens;
use syn::spanned::Spanned;
use syn::{Item, ItemMod, Visibility};

use self::paths::{MOVES, Ports, STORAGE, View, destination, sites};
use self::tokens::flatten;
use crate::modularize::ensure_allowed;
use crate::{PlanError, Sources, rewrite};

/// Fichiers écrits à la main, transformés pour l'organisation hexagonale.
pub(crate) fn sources(
    root: &Path,
    target: &Manifest,
    generated: &BTreeMap<PathBuf, String>,
) -> Result<Sources, PlanError> {
    let mut sources = Sources::new(root);
    let mut violations = Vec::new();
    let names: Vec<_> = target.modules().keys().collect();
    for name in &names {
        let mut module = Module::load(&sources, name, generated)?;
        if module.files.is_empty() {
            continue;
        }
        let ports = module.ports(&mut violations);
        // Un autre module, l'application et les tests désignent le module par son nom.
        let others = names.iter().filter(|other| other != &name);
        let mut directories: Vec<_> = others.map(|other| format!("modules/{other}")).collect();
        directories.extend(["app".to_owned(), format!("modules/{name}/tests")]);
        for directory in directories {
            for path in sources.rust_files(Path::new(&directory))? {
                let before = sources.read(&path)?;
                let view = View::Outside(name);
                let after = correct(&path, &before, view, &ports, &mut violations)?;
                if after != before {
                    sources.write(&path, rewrite::keep_format(root, &before, after)?)?;
                }
            }
        }
        module.transform(&ports, &mut violations)?;
        if violations.is_empty() {
            module.save(root, &mut sources)?;
        }
    }
    if !violations.is_empty() {
        violations.sort();
        return Err(PlanError::Blocked(violations));
    }
    ensure_allowed(&sources, target)?;
    Ok(sources)
}

/// Fichier d'un module, sous son ancien et son nouveau nom.
struct File {
    before: String,
    text: String,
    /// Chemin dans la crate, par exemple `["services", "produit"]`.
    module_path: Vec<String>,
    new: PathBuf,
}

struct Module {
    source: PathBuf,
    files: BTreeMap<PathBuf, File>,
}

impl Module {
    /// Charge un module. Il est vide s'il ne contient aucune couche.
    fn load(
        sources: &Sources,
        name: &str,
        generated: &BTreeMap<PathBuf, String>,
    ) -> Result<Self, PlanError> {
        let source = Path::new("modules").join(name).join("src");
        let mut files = BTreeMap::new();
        let mut has_layers = false;
        for path in sources.rust_files(&source)? {
            if generated.contains_key(&path) {
                continue;
            }
            let module_path = module_path(path.strip_prefix(&source).unwrap_or(&path));
            let new = module_path
                .first()
                .and_then(|layer| moved(&source, &path, layer));
            has_layers |= new.is_some();
            let before = sources.read(&path)?;
            let file = File {
                text: before.clone(),
                before,
                module_path,
                new: new.unwrap_or_else(|| path.clone()),
            };
            files.insert(path, file);
        }
        if !has_layers {
            files.clear();
        }
        Ok(Self { source, files })
    }

    /// Traits du stockage utilisés par les services, seuls éléments qu'ils peuvent y désigner.
    fn ports(&self, violations: &mut Vec<Violation>) -> Ports {
        let mut ports = Ports::new();
        for (path, file) in &self.files {
            if file
                .module_path
                .first()
                .is_none_or(|layer| layer != "services")
            {
                continue;
            }
            let Ok(syntax) = syn::parse_file(&file.text) else {
                continue;
            };
            let tokens = flatten(syntax.to_token_stream());
            for site in sites(&tokens, View::Inside(file.module_path.len())) {
                if site.layer(&tokens) != STORAGE {
                    continue;
                }
                for target in site.targets(&tokens) {
                    if let Some(port) = self.find_port(&target) {
                        let home = self.home(&port, file);
                        ports.entry(port).or_insert(home);
                    } else {
                        violations.push(Violation {
                            file: path.clone(),
                            line: site.line(&tokens),
                            message: format!(
                                "un service hexagonal n'utilise qu'un trait public du stockage, importé par son nom ; {STORAGE}::{} n'en est pas un",
                                target.join("::")
                            ),
                        });
                    }
                }
            }
        }
        ports
    }

    /// Chemin du trait public désigné, si c'en est un.
    fn find_port(&self, target: &[String]) -> Option<Vec<String>> {
        (1..=target.len()).find_map(|length| {
            let (name, module) = target[..length].split_last()?;
            let file = self.file(STORAGE, module)?;
            let syntax = syn::parse_file(&file.text).ok()?;
            let item = port::find(&syntax, name)?;
            port::is_public(item).then(|| target[..length].to_vec())
        })
    }

    fn file(&self, layer: &str, module: &[String]) -> Option<&File> {
        let is_match = |file: &&File| {
            file.module_path
                .split_first()
                .is_some_and(|(first, rest)| first == layer && rest == module)
        };
        self.files.values().find(is_match)
    }

    /// Le trait rejoint le service de même nom, sinon le premier qui l'utilise.
    fn home(&self, port: &[String], user: &File) -> Vec<String> {
        let module = &port[..port.len() - 1];
        if self.file("services", module).is_some() {
            module.to_vec()
        } else {
            user.module_path[1..].to_vec()
        }
    }

    fn transform(
        &mut self,
        ports: &Ports,
        violations: &mut Vec<Violation>,
    ) -> Result<(), PlanError> {
        let library = self.source.join("lib.rs");
        for (path, file) in &mut self.files {
            let view = View::Inside(file.module_path.len());
            file.text = correct(path, &file.text, view, ports, violations)?;
        }
        if let Some(file) = self.files.get_mut(&library) {
            let adapters = declare_layers(&library, file, violations)?;
            let path = self.source.join("adapters/mod.rs");
            let new = File {
                before: adapters.clone(),
                text: adapters,
                module_path: Vec::new(),
                new: path.clone(),
            };
            if let Some(existing) = self.files.insert(path.clone(), new) {
                violations.push(occupied(&path));
                self.files.insert(path, existing);
            }
        }
        for (port, home) in ports {
            self.move_port(port, home)?;
        }
        Ok(())
    }

    fn move_port(&mut self, port: &[String], home: &[String]) -> Result<(), PlanError> {
        let Some((name, module)) = port.split_last() else {
            return Ok(());
        };
        let locate = |layer: &str, module: &[String]| {
            let wanted = [&[layer.to_owned()], module].concat();
            let found = self
                .files
                .iter()
                .find(|(_, file)| file.module_path == wanted);
            found.map(|(path, file)| (path.clone(), file.text.clone()))
        };
        let (Some((origin, mut storage)), Some((user, mut service))) =
            (locate(STORAGE, module), locate("services", home))
        else {
            return Ok(());
        };
        let mut path = vec!["crate".to_owned(), paths::SERVICE.to_owned()];
        path.extend_from_slice(home);
        port::Move {
            origin: &origin,
            storage: &mut storage,
            service: &mut service,
            home: path.join("::"),
        }
        .apply(name)?;
        for (path, text) in [(origin, storage), (user, service)] {
            if let Some(file) = self.files.get_mut(&path) {
                file.text = text;
            }
        }
        Ok(())
    }

    fn save(self, root: &Path, sources: &mut Sources) -> Result<(), PlanError> {
        for (path, file) in self.files {
            if file.new != path {
                if root.join(&file.new).exists() {
                    return Err(PlanError::Blocked(vec![occupied(&file.new)]));
                }
                sources.remove(&path);
            }
            let text = if file.text == file.before {
                file.text
            } else {
                rewrite::keep_format(root, &file.before, file.text)?
            };
            sources.write(&file.new, text)?;
        }
        Ok(())
    }
}

fn occupied(path: &Path) -> Violation {
    Violation {
        file: path.to_owned(),
        line: 1,
        message: "ce fichier existe déjà, le renommer avant d'évoluer".to_owned(),
    }
}

fn module_path(path: &Path) -> Vec<String> {
    let mut parts: Vec<_> = path
        .with_extension("")
        .iter()
        .map(|part| part.to_string_lossy().into_owned())
        .collect();
    let is_root = parts
        .last()
        .is_some_and(|last| last == "mod" || (parts.len() == 1 && last == "lib"));
    if is_root {
        parts.pop();
    }
    parts
}

/// Nouvel emplacement d'un fichier de couche.
fn moved(source: &Path, path: &Path, layer: &str) -> Option<PathBuf> {
    let new = source.join(destination(layer)?.replace("::", "/"));
    let inside = path.strip_prefix(source).ok()?;
    Some(match inside.strip_prefix(layer) {
        Ok(rest) => new.join(rest),
        Err(_) => new.with_extension("rs"),
    })
}

/// Corrige les chemins d'un fichier.
fn correct(
    path: &Path,
    text: &str,
    view: View<'_>,
    ports: &Ports,
    violations: &mut Vec<Violation>,
) -> Result<String, PlanError> {
    let tokens = flatten(rewrite::parse(path, text)?.to_token_stream());
    let mut edits = Vec::new();
    for site in sites(&tokens, view) {
        if let Some(found) = site.edits(&tokens, ports) {
            edits.extend(found);
        } else {
            violations.push(Violation {
                file: path.to_owned(),
                line: site.line(&tokens),
                message: "importer le trait du stockage sur sa propre ligne : il change de couche"
                    .to_owned(),
            });
        }
    }
    Ok(rewrite::replace(text, edits))
}

/// Déclare les nouvelles couches et rend le contenu de `adapters/mod.rs`.
fn declare_layers(
    path: &Path,
    file: &mut File,
    violations: &mut Vec<Violation>,
) -> Result<String, PlanError> {
    let syntax = rewrite::parse(path, &file.text)?;
    let layers: Vec<&ItemMod> = syntax
        .items
        .iter()
        .filter_map(|item| match item {
            Item::Mod(item) if MOVES.iter().any(|(old, _)| item.ident == old) => Some(item),
            _ => None,
        })
        .collect();
    let is_adapter = |item: &&&ItemMod| item.ident == STORAGE || item.ident == "controllers";
    let is_public = |item: &ItemMod| matches!(item.vis, Visibility::Public(_));
    let exposes = layers.iter().filter(is_adapter).any(|item| is_public(item));
    let mut children = Vec::new();
    let mut edits = Vec::new();
    for item in layers {
        let is_simple =
            item.content.is_none() && item.attrs.iter().all(|a| a.path().is_ident("doc"));
        if !is_simple {
            violations.push(Violation {
                file: path.to_owned(),
                line: item.ident.span().start().line,
                message: format!("écrire « mod {}; » sans attribut ni contenu", item.ident),
            });
            continue;
        }
        let new = destination(&item.ident.to_string()).unwrap_or_default();
        let Some((parent, child)) = new.split_once("::") else {
            edits.push((item.ident.span().byte_range(), new.to_owned()));
            continue;
        };
        let visibility = if exposes && !is_public(item) {
            "pub(crate)"
        } else {
            "pub"
        };
        children.push(format!("{visibility} mod {child};\n"));
        let declaration = if children.len() > 1 {
            String::new()
        } else if exposes {
            format!("pub mod {parent};")
        } else {
            format!("mod {parent};")
        };
        let mut range = item.span().byte_range();
        if declaration.is_empty() && file.text[range.end..].starts_with('\n') {
            range.end += 1;
        }
        edits.push((range, declaration));
    }
    file.text = rewrite::replace(&file.text, edits);
    children.sort();
    Ok(format!(
        "//! Adaptateurs du module.\n\n{}",
        children.concat()
    ))
}
