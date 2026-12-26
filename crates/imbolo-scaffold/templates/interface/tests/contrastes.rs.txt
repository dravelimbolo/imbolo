//! Contrastes des tokens, au niveau AA de WCAG 2.1, dans chaque mode.

use std::collections::BTreeMap;

const TEXT: f64 = 4.5;
const SHAPE: f64 = 3.0;

/// Couleur, fond et contraste minimal.
const PAIRS: [(&str, &str, f64); 23] = [
    ("texte", "fond", TEXT),
    ("texte", "surface", TEXT),
    ("texte-discret", "fond", TEXT),
    ("texte-discret", "surface", TEXT),
    ("action-texte", "action", TEXT),
    ("action-texte", "action-survol", TEXT),
    ("texte", "secondaire", TEXT),
    ("texte", "secondaire-survol", TEXT),
    ("barre-texte", "barre", TEXT),
    ("erreur-texte", "erreur", TEXT),
    ("erreur-texte", "erreur-survol", TEXT),
    ("erreur", "erreur-fond", TEXT),
    ("erreur", "fond", TEXT),
    ("erreur", "surface", TEXT),
    ("succes", "succes-fond", TEXT),
    ("action", "fond", SHAPE),
    ("action", "surface", SHAPE),
    ("bordure", "fond", SHAPE),
    ("bordure", "surface", SHAPE),
    ("focus", "fond", SHAPE),
    ("focus", "surface", SHAPE),
    ("focus", "erreur-fond", SHAPE),
    ("focus", "succes-fond", SHAPE),
];

fn colors(css: &str) -> BTreeMap<&str, &str> {
    css.lines()
        .filter_map(|line| line.trim().strip_prefix("--couleur-"))
        .filter_map(|line| line.trim_end_matches(';').split_once(": "))
        .collect()
}

fn luminance(color: &str) -> f64 {
    let channel = |start: usize| {
        let value = u8::from_str_radix(&color[start..start + 2], 16).unwrap();
        let value = f64::from(value) / 255.0;
        if value <= 0.03928 {
            value / 12.92
        } else {
            ((value + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * channel(1) + 0.7152 * channel(3) + 0.0722 * channel(5)
}

fn contrast(first: &str, second: &str) -> f64 {
    let (first, second) = (luminance(first), luminance(second));
    (first.max(second) + 0.05) / (first.min(second) + 0.05)
}

/// Vérifie chaque couple. Le second mode est celui de `@media`, si le thème en a un.
pub fn check(css: &str) {
    for (mode, css) in ["principal", "secondaire"].iter().zip(css.split("@media")) {
        let colors = colors(css);
        for (front, back, minimum) in PAIRS {
            let found = contrast(colors[front], colors[back]);
            assert!(
                found >= minimum,
                "{mode} : {front} sur {back} : {found:.2}, minimum {minimum}"
            );
        }
    }
}

#[test]
fn les_couleurs_restent_lisibles() {
    check(include_str!("../styles/tokens.css"));
}
