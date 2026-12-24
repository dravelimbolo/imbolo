//! Paquets npm d'un client, dont le développeur a déjà complété la liste.

use std::collections::BTreeMap;

const START: &str = "  \"dependencies\": {\n";
const END: &str = "\n  }";

type Packages<'a> = BTreeMap<&'a str, &'a str>;

/// Découpe le texte autour de ses dépendances.
fn split(package: &str) -> Option<(&str, Packages<'_>, &str)> {
    let (before, rest) = package.split_once(START)?;
    let (list, after) = rest.split_once(END)?;
    let entries = list.lines().map(|line| {
        let (name, version) = line.trim().trim_end_matches(',').split_once(": ")?;
        Some((name, version))
    });
    Some((before, entries.collect::<Option<_>>()?, after))
}

/// Remplace les paquets de l'ancien thème par ceux du nouveau, sans toucher aux autres.
///
/// Rend `None` si le fichier n'a plus la forme attendue.
pub(super) fn exchange(package: &str, old: &str, new: &str) -> Option<String> {
    let (before, mut packages, after) = split(package)?;
    let (_, old, _) = split(old)?;
    let (_, new, _) = split(new)?;
    packages.retain(|name, _| !old.contains_key(name) || new.contains_key(name));
    for (name, version) in new {
        packages.entry(name).or_insert(version);
    }
    let lines: Vec<_> = packages
        .iter()
        .map(|(name, version)| format!("    {name}: {version}"))
        .collect();
    Some(format!("{before}{START}{}{END}{after}", lines.join(",\n")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn package(list: &[&str]) -> String {
        format!("{{\n{START}    {}{END}\n}}\n", list.join(",\n    "))
    }

    #[test]
    fn garde_les_paquets_du_developpeur() {
        let (a, b) = ("\"a\": \"^1.0.0\"", "\"b\": \"^2.0.0\"");
        let (theme, own) = ("\"m\": \"^9.0.0\"", "\"mien\": \"3\"");
        let (plain, themed) = (package(&[a, b]), package(&[a, b, theme]));
        let customized = package(&[a, b, own]);
        let changed = exchange(&customized, &plain, &themed).unwrap();
        assert_eq!(changed, package(&[a, b, theme, own]));
        assert_eq!(exchange(&changed, &themed, &plain).unwrap(), customized);
        assert_eq!(exchange("{}", &plain, &themed), None);
    }
}
