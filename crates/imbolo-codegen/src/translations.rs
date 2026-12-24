//! Textes des pages sans traduction.

use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::fmt;
use std::fs;
use std::ops::Range;
use std::path::{Path, PathBuf};

use imbolo_manifest::Manifest;
use toml_edit::DocumentMut;

use crate::{CodegenError, navigation};

const CLIENT_SOURCE: &str = "client/src";
const CLIENT_PAGES: &str = "client/src/pages";

/// Textes d'Imbolo déjà traduits. Un lien mène au fichier de `imbolo-runtime` : une crate publiée ne lit pas ses voisines.
const PROVIDED: [(&str, &str); 1] = [("en", include_str!("../traductions/en.toml"))];

/// Appels traduits, avec la place de leurs textes.
type Calls = [(&'static str, Range<usize>)];
const SERVER: &Calls = &[("frame.t(", 0..1), ("frame.count(", 1..3)];
const CLIENT: &Calls = &[("t(", 0..1)];

/// Texte affiché tel quel dans une des langues du projet.
#[derive(Debug, PartialEq, Eq)]
pub struct Untranslated {
    /// Fichier et ligne où il est écrit.
    pub path: PathBuf,
    /// Première ligne : 1.
    pub line: usize,
    /// Phrase, où chaque valeur est remplacée par `{}`.
    pub text: String,
    /// Fichier à compléter.
    pub file: PathBuf,
}

impl fmt::Display for Untranslated {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (path, file) = (self.path.display(), self.file.display());
        write!(
            formatter,
            "{path}:{} : « {} » n'est pas traduit dans {file}",
            self.line, self.text
        )
    }
}

/// Phrases et traductions d'un fichier.
type Texts = BTreeMap<String, String>;

/// Cherche les textes des pages sans traduction. Sans le réglage `langues`, il n'y en a pas.
///
/// # Errors
///
/// Renvoie une erreur si une page ou une traduction est illisible.
pub fn untranslated(root: &Path, manifest: &Manifest) -> Result<Vec<Untranslated>, CodegenError> {
    let mut missing = Vec::new();
    // La première langue est celle du code.
    for code in manifest.languages().iter().skip(1) {
        let file = PathBuf::from(format!("traductions/{code}.toml"));
        let common = common(root, code)?;
        let shared = Check {
            root,
            known: &common,
            file: &file,
        };
        missing.extend(shared.visit(Path::new("interface/templates"), SERVER)?);
        // Les écrans d'un module sont contrôlés avec lui.
        missing.extend(shared.visit(Path::new(CLIENT_SOURCE), CLIENT)?);
        for module in manifest.modules().keys() {
            let directory = Path::new("modules").join(module);
            let file = directory.join(&file);
            let mut known = common.clone();
            known.extend(read(root, &file)?);
            let check = Check {
                root,
                known: &known,
                file: &file,
            };
            missing.extend(check.visit(&directory.join("templates"), SERVER)?);
            missing.extend(check.visit(&Path::new(CLIENT_PAGES).join(module), CLIENT)?);
            let titles = navigation::titles(root, module, manifest)?.into_iter();
            missing.extend(titles.filter_map(|(path, line, text)| check.verify(&path, line, text)));
        }
    }
    // Un texte répété n'est à traduire qu'une fois.
    let mut kept: Vec<Untranslated> = Vec::new();
    for found in missing {
        let is_same =
            |other: &Untranslated| (&other.text, &other.file) == (&found.text, &found.file);
        if !kept.iter().any(is_same) {
            kept.push(found);
        }
    }
    Ok(kept)
}

/// Toutes les traductions d'une langue : Imbolo, le projet, puis ses modules.
pub(crate) fn merged(root: &Path, manifest: &Manifest, code: &str) -> Result<Texts, CodegenError> {
    let mut texts = common(root, code)?;
    for module in manifest.modules().keys() {
        let path = format!("modules/{module}/traductions/{code}.toml");
        texts.extend(read(root, Path::new(&path))?);
    }
    Ok(texts)
}

fn common(root: &Path, code: &str) -> Result<Texts, CodegenError> {
    let path = PathBuf::from(format!("traductions/{code}.toml"));
    let mut texts = match PROVIDED.iter().find(|(known, _)| *known == code) {
        Some((_, text)) => parse(&path, text)?,
        None => Texts::new(),
    };
    texts.extend(read(root, &path)?);
    Ok(texts)
}

struct Check<'a> {
    root: &'a Path,
    known: &'a Texts,
    file: &'a Path,
}

impl Check<'_> {
    fn visit(&self, directory: &Path, calls: &Calls) -> Result<Vec<Untranslated>, CodegenError> {
        let mut missing = Vec::new();
        let Ok(entries) = fs::read_dir(self.root.join(directory)) else {
            return Ok(missing);
        };
        let names: Result<Vec<_>, _> = entries
            .map(|entry| entry.map(|entry| entry.file_name()))
            .collect();
        let mut names = names.map_err(failed(directory))?;
        names.sort_unstable();
        for name in names {
            let path = directory.join(&name);
            if self.root.join(&path).is_dir() {
                if !self.is_elsewhere(&path) {
                    missing.extend(self.visit(&path, calls)?);
                }
            } else if is_page(&path) {
                let text = fs::read_to_string(self.root.join(&path)).map_err(failed(&path))?;
                let found = phrases(&text, calls).into_iter();
                missing.extend(found.filter_map(|(offset, phrase)| {
                    let line = text[..offset].matches('\n').count() + 1;
                    self.verify(&path, line, phrase)
                }));
            }
        }
        Ok(missing)
    }

    /// Le menu généré reprend des titres contrôlés dans leur module, comme leurs écrans.
    fn is_elsewhere(&self, path: &Path) -> bool {
        let screens = path.parent() == Some(Path::new(CLIENT_PAGES));
        let module = path.file_name().map(|name| Path::new("modules").join(name));
        path.ends_with("generated")
            || screens && module.is_some_and(|module| self.root.join(module).is_dir())
    }

    fn verify(&self, path: &Path, line: usize, text: String) -> Option<Untranslated> {
        let has_letters = text.replace("{}", "").chars().any(char::is_alphabetic);
        let mut known = self.known.keys();
        let is_known = known.any(|key| covers(&anonymous(key), &anonymous(&text)));
        (has_letters && !is_known).then(|| Untranslated {
            path: path.to_owned(),
            line,
            text,
            file: self.file.to_owned(),
        })
    }
}

/// Fichier qui peut contenir un texte à traduire. Un test cherche les textes du code.
fn is_page(path: &Path) -> bool {
    let extension = path.extension().and_then(OsStr::to_str);
    let is_test = path
        .file_stem()
        .is_some_and(|name| Path::new(name).extension() == Some(OsStr::new("test")));
    !is_test && matches!(extension, Some("html" | "ts" | "tsx" | "vue"))
}

fn failed(path: &Path) -> impl FnOnce(std::io::Error) -> CodegenError {
    let path = path.to_owned();
    move |source| CodegenError::Io { path, source }
}

fn read(root: &Path, path: &Path) -> Result<Texts, CodegenError> {
    if !root.join(path).is_file() {
        return Ok(Texts::new());
    }
    let text = fs::read_to_string(root.join(path)).map_err(failed(path))?;
    parse(path, &text)
}

fn parse(path: &Path, text: &str) -> Result<Texts, CodegenError> {
    let unsupported = |message| CodegenError::Unsupported {
        path: path.to_owned(),
        message,
    };
    let document: DocumentMut = text
        .parse()
        .map_err(|error| unsupported(format!("traductions illisibles : {error}")))?;
    let texts = document.iter().map(|(key, value)| {
        let value = value.as_str();
        let value = value
            .ok_or_else(|| unsupported(format!("la traduction de « {key} » doit être un texte")))?;
        Ok((key.to_owned(), value.to_owned()))
    });
    texts.collect()
}

/// `{nom} introuvable` devient `{} introuvable` : le nom d'une valeur est libre.
fn anonymous(key: &str) -> String {
    let mut parts = key.split('{');
    let mut text = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        text += "{}";
        text += part.split_once('}').map_or(part, |(_, after)| after);
    }
    text
}

/// Indique si une clé traduit ce texte, comme `{} introuvable` pour `page introuvable`.
fn covers(key: &str, text: &str) -> bool {
    let Some((start, rest)) = key.split_once("{}") else {
        return key == text;
    };
    let (middle, end) = rest.rsplit_once("{}").unwrap_or(("", rest));
    let inside = text.strip_prefix(start);
    let Some(mut inside) = inside.and_then(|text| text.strip_suffix(end)) else {
        return false;
    };
    for part in middle.split("{}").filter(|part| !part.is_empty()) {
        let Some((value, next)) = inside.split_once(part) else {
            return false;
        };
        if value.is_empty() {
            return false;
        }
        inside = next;
    }
    !inside.is_empty()
}

/// Textes d'une page, avec leur position. Une variable seule n'a pas de texte.
fn phrases(text: &str, calls: &Calls) -> Vec<(usize, String)> {
    let mut found = Vec::new();
    for (call, places) in calls {
        for (start, _) in text.match_indices(call) {
            // `t(` n'est ni la fin d'un autre nom ni une méthode.
            let is_name = |c: char| c.is_alphanumeric() || matches!(c, '_' | '.' | '$');
            if text[..start].ends_with(is_name) {
                continue;
            }
            let arguments = arguments(&text[start + call.len()..]);
            let texts = arguments.iter().skip(places.start).take(places.len());
            let texts = texts.filter_map(|parts| phrase(parts));
            found.extend(texts.map(|text| (start, text)));
        }
    }
    found.sort();
    found
}

/// Morceau d'un argument : un texte, ou une valeur calculée.
enum Part {
    Text(String),
    Value,
}

/// Une phrase contient au moins un texte ; chaque valeur y devient `{}`.
fn phrase(parts: &[Part]) -> Option<String> {
    let has_text = parts.iter().any(|part| matches!(part, Part::Text(_)));
    has_text.then(|| {
        let parts = parts.iter().map(|part| match part {
            Part::Text(text) => text,
            Part::Value => "{}",
        });
        parts.collect()
    })
}

/// Découpe les arguments d'un appel jusqu'à sa parenthèse fermante.
fn arguments(text: &str) -> Vec<Vec<Part>> {
    let mut arguments = vec![Vec::new()];
    let mut depth = 0_usize;
    let mut characters = text.chars();
    while let Some(character) = characters.next() {
        let is_nested = depth > 0;
        match character {
            '"' | '\'' => {
                let text = quoted(&mut characters, character);
                if !is_nested {
                    push(&mut arguments, Part::Text(text));
                }
                continue;
            }
            ')' | ']' if !is_nested => break,
            ')' | ']' => depth -= 1,
            '(' | '[' => depth += 1,
            ',' if !is_nested => {
                arguments.push(Vec::new());
                continue;
            }
            '~' => continue,
            _ if character.is_whitespace() => continue,
            _ => {}
        }
        push(&mut arguments, Part::Value);
    }
    arguments
}

/// Plusieurs caractères d'un même calcul forment une seule valeur.
fn push(arguments: &mut [Vec<Part>], part: Part) {
    let Some(parts) = arguments.last_mut() else {
        return;
    };
    if !matches!((&part, parts.last()), (Part::Value, Some(Part::Value))) {
        parts.push(part);
    }
}

fn quoted(characters: &mut std::str::Chars<'_>, end: char) -> String {
    let mut text = String::new();
    while let Some(character) = characters.next() {
        match character {
            '\\' => text.extend(characters.next()),
            _ if character == end => break,
            _ => text.push(character),
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lit_les_textes_des_deux_syntaxes() {
        let text = r#"{{ frame.t("Créer") }} {{ frame.t(TITLE) }}
<a :aria-label="frame.t('Modifier l\'élément ' ~ item.id(1, "x"))">{{ frame.t("page " ~ (page + 1) ~ " sur " ~ pages) }}
{{ frame.count(total, "élément", "éléments") }} {{ frame.t(form.error("nom")) }}"#;
        let found: Vec<_> = phrases(text, SERVER)
            .into_iter()
            .map(|(_, text)| text)
            .collect();
        let expected = [
            "Créer",
            "Modifier l'élément {}",
            "page {} sur {}",
            "élément",
            "éléments",
        ];
        assert_eq!(found, expected);
        let text = r#"import(x) this.t("Non") {t("Lire {id}", { id: "a" })} t('Oui')"#;
        let found = phrases(text, CLIENT).into_iter().map(|(_, text)| text);
        assert_eq!(found.collect::<Vec<_>>(), ["Lire {id}", "Oui"]);
        assert!(covers("page {} sur {}", "page {} sur {}"));
        assert!(covers(
            "L'application {} marche. Voir {}.",
            "L'application x marche. Voir y."
        ));
        assert!(!covers("page {} sur {}", "page 1"));
        assert!(!covers("Relier {}", "Relier "));
        assert_eq!(anonymous("{nom} {id} introuvable"), "{} {} introuvable");
    }
}
