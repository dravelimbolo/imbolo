//! Cookies liés à l'identité, inaccessibles au JavaScript.

use axum::http::{HeaderMap, HeaderValue, header};

use crate::protection::is_development;

/// Cookie qui porte la session ouverte.
pub const SESSION: Cookie = Cookie("session");
/// Cookie qui relie un navigateur à une connexion externe en cours.
pub const SIGN_IN: Cookie = Cookie("connexion");

/// Cookie protégé.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cookie(&'static str);

impl Cookie {
    /// Nom dans l'environnement actuel.
    #[must_use]
    pub fn name(self) -> String {
        self.name_for(is_development())
    }

    /// Le préfixe `__Host-` interdit à un sous-domaine de poser ce cookie. Sans HTTPS,
    /// les navigateurs le refusent.
    fn name_for(self, development: bool) -> String {
        let prefix = if development { "" } else { "__Host-" };
        format!("{prefix}{}", self.0)
    }

    /// Lit la valeur envoyée par le navigateur.
    #[must_use]
    pub fn read(self, headers: &HeaderMap) -> Option<String> {
        find(headers, &self.name())
    }

    /// En-tête qui pose le cookie.
    ///
    /// Rend `None` si la valeur contient un caractère interdit dans un en-tête.
    #[must_use]
    pub fn open(self, value: &str, seconds: u64) -> Option<HeaderValue> {
        HeaderValue::from_str(&self.text(value, seconds, is_development())).ok()
    }

    /// En-tête qui efface le cookie.
    #[must_use]
    pub fn close(self) -> Option<HeaderValue> {
        self.open("", 0)
    }

    fn text(self, value: &str, seconds: u64, development: bool) -> String {
        let secure = if development { "" } else { "; Secure" };
        let name = self.name_for(development);
        format!("{name}={value}; Path=/; HttpOnly; SameSite=Lax; Max-Age={seconds}{secure}")
    }
}

/// En-tête qui retient une préférence d'affichage, lisible par les écrans du client.
///
/// Sans valeur, le cookie est effacé. Il ne doit rien contenir de secret. Rend `None` si la
/// valeur contient un caractère interdit dans un en-tête.
#[must_use]
pub fn preference(name: &str, value: Option<&str>, seconds: u64) -> Option<HeaderValue> {
    let secure = if is_development() { "" } else { "; Secure" };
    let (value, seconds) = value.map_or(("", 0), |value| (value, seconds));
    let text = format!("{name}={value}; Path=/; SameSite=Lax; Max-Age={seconds}{secure}");
    HeaderValue::from_str(&text).ok()
}

/// Lit une préférence posée par [`preference`]. N'importe qui peut écrire cette valeur.
#[must_use]
pub fn read_preference(headers: &HeaderMap, name: &str) -> Option<String> {
    find(headers, name)
}

pub(crate) fn find(headers: &HeaderMap, name: &str) -> Option<String> {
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
        let cookie = SESSION.text("abc", 60, false);
        assert_eq!(
            cookie,
            "__Host-session=abc; Path=/; HttpOnly; SameSite=Lax; Max-Age=60; Secure"
        );
        assert!(!SESSION.text("abc", 60, true).contains("Secure"));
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
