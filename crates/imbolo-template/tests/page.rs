//! Page affichée avec une donnée malveillante.

#![allow(clippy::unwrap_used)]

use askama::Template;

#[imbolo_template::vue("page.vue.html")]
struct Page<F: Fn(u8, u8) -> u8> {
    /// Des types à virgules ne sont pas pris pour des champs.
    #[allow(dead_code)]
    r#type: std::collections::BTreeMap<String, (F, Vec<u8>)>,
    pub(crate) nom: String,
    prix: Vec<i64>,
}

#[test]
fn protege_chaque_valeur() {
    let nom = "\"><script>alert(1)</script>{{ 1 }}{% raw %}".to_owned();
    let prix = vec![5, 7];
    let mut page = Page {
        r#type: std::collections::BTreeMap::new(),
        nom,
        prix,
    };
    page.r#type
        .insert(String::new(), (|a, b| a + b, Vec::new()));
    let text = page.render().unwrap();
    assert!(!text.contains("<script>"), "{text}");
    // Titre de la page, titre de la carte, deux attributs, un bouton et deux choix.
    let safe = "&#34;&#62;&#60;script&#62;alert(1)&#60;/script&#62;{{ 1 }}{% raw %}";
    assert_eq!(text.matches(safe).count(), 7, "{text}");
    assert!(
        text.contains(">1 : 5</p>") && text.contains(">2 : 7</p>"),
        "{text}"
    );
    assert!(
        text.contains("<p>Peu</p>") && !text.contains("Beaucoup"),
        "{text}"
    );
}
