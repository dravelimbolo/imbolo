use std::path::Path;

use super::*;

fn languages() -> Languages {
    Languages::new(&["fr", "en"]).unwrap()
}

#[test]
fn choisit_seulement_une_langue_declaree() {
    let choose = |cookie, header| languages().choose(cookie, header).code();
    assert_eq!(choose(None, None), "fr");
    assert_eq!(choose(None, Some("en-GB,fr;q=0.5")), "en");
    assert_eq!(choose(None, Some("de, fr;q=0.2, en;q=0.9")), "en");
    assert_eq!(choose(None, Some("en;q=0, *")), "fr");
    assert_eq!(choose(Some("en"), Some("fr")), "en");
    for unknown in ["de", "../en", "", "en;q=x"] {
        assert_eq!(choose(Some(unknown), Some(unknown)), "fr", "{unknown}");
    }
}

#[test]
fn reprend_les_valeurs_sans_les_interpreter() {
    let languages = languages();
    let english = languages.choose(Some("en"), None);
    for (french, expected) in [
        ("est obligatoire", "is required"),
        ("produit 12 introuvable", "produit 12 not found"),
        ("255 caractères au maximum", "255 characters at most"),
        ("{id} <b> introuvable", "{id} <b> not found"),
        (" introuvable", " introuvable"),
        ("phrase du projet", "phrase du projet"),
    ] {
        assert_eq!(english.translate(french), expected);
    }
    let french = languages.choose(None, None);
    assert_eq!(french.translate("est obligatoire"), "est obligatoire");
}

#[test]
fn le_projet_complete_et_remplace_les_messages() {
    let added = "\"est obligatoire\" = \"must be filled\"\n\"{a} sur {b}\" = \"{b}: {a} {c}\"";
    let languages = languages().with("en", added).unwrap();
    let english = languages.choose(Some("en"), None);
    assert_eq!(english.translate("est obligatoire"), "must be filled");
    assert_eq!(english.translate("2 sur 5"), "5: 2 {c}");
    assert_eq!(english.translate("champ inconnu"), "unknown field");
    assert!(languages.clone().with("de", "").is_err());
    assert!(languages.with("en", "phrase = 3").is_err());
    assert!(Languages::new(&[]).is_err());
}

/// Un message ajouté sans traduction doit faire échouer ce test.
#[test]
fn chaque_message_d_imbolo_est_traduit() {
    let languages = languages();
    let english = languages.choose(Some("en"), None);
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let mut messages = Vec::new();
    for name in [
        "imbolo-runtime",
        "imbolo-auth",
        "imbolo-data",
        "imbolo-mail",
    ] {
        collect(&crates.join(name).join("src"), &mut messages);
    }
    assert!(messages.len() > 40, "{messages:?}");
    messages.retain(|text| english.translate(text) == *text);
    assert!(messages.is_empty(), "sans traduction : {messages:#?}");
}

/// Phrases placées juste après une famille d'erreur, hors des tests.
fn collect(directory: &Path, messages: &mut Vec<String>) {
    for entry in std::fs::read_dir(directory).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            collect(&path, messages);
            continue;
        }
        let text = std::fs::read_to_string(&path).unwrap();
        let text = text.split("#[cfg(test)]").next().unwrap();
        if path.ends_with("tests.rs") {
            continue;
        }
        // `io::Error` va au journal, jamais à la personne.
        let text = text.replace("io::Error::new(", "");
        for (start, next) in [("Error::new(", "ErrorKind::"), ("invalid(", "\"")] {
            let calls = text.split(start).skip(1).map(str::trim_start);
            for call in calls.filter(|call| call.starts_with(next)) {
                let call = call.split(';').next().unwrap();
                let is_internal = call.contains("fuseau inconnu");
                let quoted = call.split('"').nth(1);
                // Chaque message est une phrase : un seul mot est du code.
                let quoted = quoted.filter(|text| text.contains(' ') && !is_internal);
                messages.extend(quoted.map(ToOwned::to_owned));
            }
        }
    }
}
