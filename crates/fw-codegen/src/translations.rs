//! Textes des pages sans traduction.

use std::collections::BTreeSet;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use fw_manifest::Manifest;
use toml_edit::DocumentMut;

use crate::{CodegenError, navigation};

/// Textes d'Imbolo déjà traduits.
const PROVIDED: [(&str, &str); 1] = [("en", include_str!("../../fw-runtime/traductions/en.toml"))];

/// Appels dont les textes sont traduits, et nombre de textes de chacun.
const CALLS: [(&str, usize); 2] = [("frame.t(", 1), ("frame.count(", 2)];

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
        let provided = PROVIDED.iter().find(|(known, _)| known == code);
        let mut common = BTreeSet::new();
        if let Some((_, text)) = provided {
            common.extend(keys(&file, text)?);
        }
        common.extend(read_keys(root, &file)?);
        let check = Check {
            root,
            known: &common,
            file: &file,
        };
        check.templates(Path::new("interface/templates"), &mut missing)?;
        for module in manifest.modules().keys() {
            let directory = Path::new("modules").join(module);
            let file = directory.join(&file);
            let mut known = read_keys(root, &file)?;
            known.extend(common.iter().cloned());
            let check = Check {
                root,
                known: &known,
                file: &file,
            };
            check.templates(&directory.join("templates"), &mut missing)?;
            check.titles(module, manifest, &mut missing)?;
        }
    }
    Ok(missing)
}

struct Check<'a> {
    root: &'a Path,
    known: &'a BTreeSet<String>,
    file: &'a Path,
}

impl Check<'_> {
    fn templates(
        &self,
        directory: &Path,
        missing: &mut Vec<Untranslated>,
    ) -> Result<(), CodegenError> {
        let Ok(entries) = fs::read_dir(self.root.join(directory)) else {
            return Ok(());
        };
        let names: Result<BTreeSet<_>, _> = entries
            .map(|entry| entry.map(|entry| entry.file_name()))
            .collect();
        for name in names.map_err(failed(directory))? {
            let path = directory.join(&name);
            if self.root.join(&path).is_dir() {
                // Le menu reprend les titres, contrôlés dans leur module.
                if name != "generated" {
                    self.templates(&path, missing)?;
                }
            } else if path
                .extension()
                .is_some_and(|extension| extension == "html")
            {
                let text = fs::read_to_string(self.root.join(&path)).map_err(failed(&path))?;
                for (offset, phrase) in phrases(&text) {
                    let line = text[..offset].matches('\n').count() + 1;
                    self.verify(&path, line, phrase, missing);
                }
            }
        }
        Ok(())
    }

    fn titles(
        &self,
        module: &str,
        manifest: &Manifest,
        missing: &mut Vec<Untranslated>,
    ) -> Result<(), CodegenError> {
        for (path, line, title) in navigation::titles(self.root, module, manifest)? {
            self.verify(&path, line, title, missing);
        }
        Ok(())
    }

    fn verify(&self, path: &Path, line: usize, text: String, missing: &mut Vec<Untranslated>) {
        let has_letters = text.replace("{}", "").chars().any(char::is_alphabetic);
        let is_known = self.known.iter().any(|key| covers(key, &text));
        // Un texte répété n'est à traduire qu'une fois.
        let is_reported = |found: &Untranslated| found.text == text && found.file == self.file;
        if has_letters && !is_known && !missing.iter().any(is_reported) {
            missing.push(Untranslated {
                path: path.to_owned(),
                line,
                text,
                file: self.file.to_owned(),
            });
        }
    }
}

fn failed(path: &Path) -> impl FnOnce(std::io::Error) -> CodegenError {
    let path = path.to_owned();
    move |source| CodegenError::Io { path, source }
}

fn read_keys(root: &Path, path: &Path) -> Result<BTreeSet<String>, CodegenError> {
    if !root.join(path).is_file() {
        return Ok(BTreeSet::new());
    }
    let text = fs::read_to_string(root.join(path)).map_err(failed(path))?;
    keys(path, &text)
}

fn keys(path: &Path, text: &str) -> Result<BTreeSet<String>, CodegenError> {
    let unsupported = |message| CodegenError::Unsupported {
        path: path.to_owned(),
        message,
    };
    let document: DocumentMut = text
        .parse()
        .map_err(|error| unsupported(format!("traductions illisibles : {error}")))?;
    let mut keys = BTreeSet::new();
    for (key, value) in document.iter() {
        if value.as_str().is_none() {
            return Err(unsupported(format!(
                "la traduction de « {key} » doit être un texte"
            )));
        }
        keys.insert(anonymous(key));
    }
    Ok(keys)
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
fn phrases(text: &str) -> Vec<(usize, String)> {
    let mut found = Vec::new();
    for (call, count) in CALLS {
        for (start, _) in text.match_indices(call) {
            let arguments = arguments(&text[start + call.len()..]);
            let texts = arguments.iter().rev().take(count).rev();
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
        let found: Vec<_> = phrases(text).into_iter().map(|(_, text)| text).collect();
        let expected = [
            "Créer",
            "Modifier l'élément {}",
            "page {} sur {}",
            "élément",
            "éléments",
        ];
        assert_eq!(found, expected);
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
