//! Noms acceptés pour un projet.

/// Noms déjà pris par la structure du projet, Cargo ou ses dépendances.
const RESERVED: [&str; 18] = [
    "app",
    "axum",
    "build",
    "core",
    "examples",
    "fw",
    "imbolo-admin",
    "imbolo-auth",
    "imbolo-certificates",
    "imbolo-data",
    "imbolo-mail",
    "imbolo-runtime",
    "imbolo-template",
    "std",
    "test",
    "tokio",
    "wiring",
    "deps",
];

/// Vérifie qu'un nom convient à un dossier, un paquet et un exécutable.
///
/// # Errors
///
/// Renvoie la règle enfreinte.
pub fn validate(name: &str) -> Result<(), &'static str> {
    let is_allowed = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-';
    if !name.starts_with(|c: char| c.is_ascii_lowercase()) || !name.chars().all(is_allowed) {
        return Err("utiliser des minuscules, des chiffres et -, en commençant par une lettre");
    }
    if name.ends_with('-') || name.contains("--") {
        return Err("un tiret doit séparer deux mots");
    }
    if name.ends_with("-contract") || name.ends_with("-service") {
        return Err("les fins -contract et -service sont réservées aux modules");
    }
    if name.len() > 50 {
        return Err("50 caractères au maximum");
    }
    if RESERVED.contains(&name) {
        return Err("ce nom est réservé");
    }
    Ok(())
}
