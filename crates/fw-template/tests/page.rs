//! Page affichée avec une donnée malveillante.

#![allow(clippy::unwrap_used)]

use askama::Template;

#[fw_template::vue("page.vue.html")]
struct Page {
    nom: String,
    prix: Vec<i64>,
}

#[test]
fn protege_chaque_valeur() {
    let nom = "\"><script>alert(1)</script>{{ 1 }}{% raw %}".to_owned();
    let prix = vec![5, 7];
    let text = Page { nom, prix }.render().unwrap();
    assert!(!text.contains("<script>"), "{text}");
    // Titre de la page, titre de la carte, deux attributs et un bouton.
    let safe = "&#34;&#62;&#60;script&#62;alert(1)&#60;/script&#62;{{ 1 }}{% raw %}";
    assert_eq!(text.matches(safe).count(), 5, "{text}");
    assert!(
        text.contains(">1 : 5</p>") && text.contains(">2 : 7</p>"),
        "{text}"
    );
    assert!(
        text.contains("<p>Peu</p>") && !text.contains("Beaucoup"),
        "{text}"
    );
}
