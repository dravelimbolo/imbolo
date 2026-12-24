//! Ligne du gabarit à l'origine d'une erreur du compilateur.
//!
//! Le compilateur désigne la structure de la page, jamais son gabarit. Le nom fautif y est
//! donc recherché.

use std::fmt::Write;
use std::fs;
use std::path::Path;

/// Au-delà, la liste n'aide plus.
const MAXIMUM: usize = 5;
/// Lignes qui séparent la structure de l'attribut nommant son gabarit.
const NEAR: usize = 4;

/// Ajoute à la sortie de Cargo les lignes de gabarit qui emploient un nom inconnu.
#[must_use]
pub fn locate(root: &Path, output: &str) -> String {
    let mut found = Vec::new();
    let mut name = None;
    for line in output.lines() {
        if line.starts_with("error") {
            name = unknown(line);
        } else if let (Some(place), Some(wanted)) = (line.trim().strip_prefix("--> "), name) {
            found.extend(uses(root, place, wanted).unwrap_or_default());
            name = None;
        }
    }
    found.dedup();
    let mut text = output.to_owned();
    if !found.is_empty() {
        text.push_str("\nDans le gabarit :");
    }
    for line in found.iter().take(MAXIMUM) {
        // Écrire dans une chaîne n'échoue pas.
        let _ = write!(text, "\n  {line}");
    }
    text
}

/// Nom cité par une erreur sur un champ, une méthode ou une variable.
fn unknown(line: &str) -> Option<&str> {
    let kinds = ["no field `", "no method named `", "cannot find value `"];
    let start = kinds.iter().find_map(|kind| line.split_once(kind))?.1;
    start.split('`').next()
}

/// `place` est écrit `chemin.rs:ligne:colonne`.
fn uses(root: &Path, place: &str, name: &str) -> Option<Vec<String>> {
    let mut parts = place.rsplitn(3, ':').skip(1);
    let line: usize = parts.next()?.parse().ok()?;
    let source = Path::new(parts.next()?);
    let text = fs::read_to_string(root.join(source)).ok()?;
    let near = text.lines().skip(line.checked_sub(1)?).take(NEAR);
    let template = near.into_iter().find_map(|line| {
        let marks = ["vue(\"", "template(path = \""];
        let start = marks.iter().find_map(|mark| line.split_once(mark))?.1;
        start.split('"').next()
    })?;
    let package = source.ancestors().skip(1);
    let mut package = package.filter(|path| root.join(path).join("Cargo.toml").is_file());
    let path = package.next()?.join("templates").join(template);
    let template = fs::read_to_string(root.join(&path)).ok()?;
    let lines = template.lines().enumerate();
    let lines = lines.filter(|(_, line)| {
        // `.length` est traduit avec `iter`, que le gabarit ne contient pas.
        has_word(line, name) || name == "iter" && has_word(line, "length")
    });
    Some(
        lines
            .map(|(index, line)| format!("{}:{} : {}", path.display(), index + 1, line.trim()))
            .collect(),
    )
}

fn has_word(line: &str, name: &str) -> bool {
    let is_name = |c: char| c.is_alphanumeric() || c == '_';
    line.match_indices(name).any(|(index, _)| {
        !line[..index].ends_with(is_name) && !line[index + name.len()..].starts_with(is_name)
    })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    #[test]
    fn ajoute_la_ligne_du_gabarit() {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path();
        for (path, text) in [
            ("Cargo.toml", ""),
            ("modules/a/Cargo.toml", ""),
            (
                "modules/a/src/vue.rs",
                "\n#[imbolo_template::vue(\"p/liste.vue.html\")]\nstruct A;",
            ),
            (
                "modules/a/src/askama.rs",
                "#[derive(Template)]\n#[template(path = \"p/a.html\")]",
            ),
            (
                "modules/a/templates/p/liste.vue.html",
                "nom\n{{ item.nom_long.length }}\n{{ item.nom }}",
            ),
            ("modules/a/templates/p/a.html", "{{ item.nom }}"),
        ] {
            let path = root.join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
        let output = |file: &str, line| {
            format!(
                "error[E0609]: no field `nom` on type `&Row`\n  --> modules/a/src/{file}.rs:{line}:1\n"
            )
        };
        let vue = locate(root, &output("vue", 2));
        assert!(
            vue.contains("modules/a/templates/p/liste.vue.html:3 : {{ item.nom }}"),
            "{vue}"
        );
        assert!(!vue.contains("liste.vue.html:2"), "{vue}");
        let length = output("vue", 2).replace("field `nom`", "method named `iter`");
        assert!(locate(root, &length).contains("liste.vue.html:2"));
        let askama = locate(root, &output("askama", 1));
        assert!(
            askama.contains("modules/a/templates/p/a.html:1"),
            "{askama}"
        );
        // Une autre erreur, ou un fichier absent, laisse la sortie intacte.
        for text in [
            "error: autre\n --> modules/a/src/vue.rs:2:1",
            &output("absent", 1),
        ] {
            assert_eq!(locate(root, text), text);
        }
    }
}
