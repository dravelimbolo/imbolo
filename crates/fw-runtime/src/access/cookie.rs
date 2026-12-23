//! Cookie de session.

use axum::http::{HeaderMap, HeaderValue, header};

use crate::protection::is_development;

/// Le préfixe `__Host-` interdit à un sous-domaine de poser ce cookie.
const SECURE_NAME: &str = "__Host-session";
/// Sans HTTPS, les navigateurs refusent le préfixe.
const DEVELOPMENT_NAME: &str = "session";

/// Nom du cookie dans l'environnement actuel.
pub(crate) fn name() -> &'static str {
    name_for(is_development())
}

fn name_for(development: bool) -> &'static str {
    if development {
        DEVELOPMENT_NAME
    } else {
        SECURE_NAME
    }
}

/// Lit le jeton de session d'une requête.
#[must_use]
pub fn read(headers: &HeaderMap) -> Option<String> {
    find(headers, name())
}

/// Cookie qui ouvre une session, inaccessible au JavaScript.
///
/// Rend `None` si le jeton contient un caractère interdit dans un en-tête.
#[must_use]
pub fn open(token: &str, seconds: u64) -> Option<HeaderValue> {
    HeaderValue::from_str(&text(token, seconds, is_development())).ok()
}

/// Cookie qui efface la session du navigateur.
#[must_use]
pub fn close() -> Option<HeaderValue> {
    open("", 0)
}

fn text(token: &str, seconds: u64, development: bool) -> String {
    let secure = if development { "" } else { "; Secure" };
    let name = name_for(development);
    format!("{name}={token}; Path=/; HttpOnly; SameSite=Lax; Max-Age={seconds}{secure}")
}

fn find(headers: &HeaderMap, name: &str) -> Option<String> {
    let lines = headers.get_all(header::COOKIE).iter();
    lines
        .filter_map(|line| line.to_str().ok())
        .flat_map(|line| line.split(';'))
        .filter_map(|pair| pair.trim().split_once('='))
        .find(|(found, value)| *found == name && !value.is_empty())
        .map(|(_, value)| value.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn protege_le_cookie_hors_developpement() {
        let cookie = text("abc", 60, false);
        assert_eq!(
            cookie,
            "__Host-session=abc; Path=/; HttpOnly; SameSite=Lax; Max-Age=60; Secure"
        );
        assert!(!text("abc", 60, true).contains("Secure"));
    }

    #[test]
    fn retrouve_le_jeton_parmi_les_cookies() {
        let mut headers = HeaderMap::new();
        headers.append(
            header::COOKIE,
            HeaderValue::from_static("a=1; xsession=non"),
        );
        assert_eq!(find(&headers, "session"), None);
        headers.append(
            header::COOKIE,
            HeaderValue::from_static("session=; session=oui"),
        );
        assert_eq!(find(&headers, "session").as_deref(), Some("oui"));
    }
}
