//! Fournisseurs configurés par l'environnement.

use std::env;

use reqwest::Url;

/// Fournisseurs proposés, séparés par des virgules.
const PROVIDERS_VARIABLE: &str = "FW_AUTH_PROVIDERS";
/// Adresse de l'application vue par les navigateurs.
const PUBLIC_URL_VARIABLE: &str = "FW_PUBLIC_URL";

/// Façon d'interroger un fournisseur.
#[derive(Clone)]
pub(crate) enum Protocol {
    /// OpenID Connect : tout se déduit de l'adresse de l'émetteur.
    OpenId { issuer: String },
    /// GitHub ne propose qu'OAuth 2.0.
    GitHub { site: String, api: String },
}

#[derive(Clone)]
pub(crate) struct Provider {
    pub(crate) name: String,
    pub(crate) client_id: String,
    pub(crate) client_secret: String,
    pub(crate) redirect_url: String,
    pub(crate) protocol: Protocol,
}

/// Lit les fournisseurs. L'erreur cite la variable, jamais sa valeur.
pub(crate) fn from_env() -> Result<Vec<Provider>, String> {
    let names = env::var(PROVIDERS_VARIABLE).unwrap_or_default();
    let names: Vec<_> = names
        .split(',')
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .collect();
    if names.is_empty() {
        return Ok(Vec::new());
    }
    let public_url = required(PUBLIC_URL_VARIABLE)?;
    ensure_secure(PUBLIC_URL_VARIABLE, &public_url)?;
    names
        .into_iter()
        .map(|name| provider(name, public_url.trim_end_matches('/')))
        .collect()
}

fn provider(name: &str, public_url: &str) -> Result<Provider, String> {
    let is_name = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit();
    if name.len() > 40 || !name.chars().all(is_name) {
        return Err(format!("{PROVIDERS_VARIABLE} : nom « {name} » invalide"));
    }
    let variable = |suffix: &str| format!("FW_AUTH_{}_{suffix}", name.to_uppercase());
    let protocol = match name {
        "github" => Protocol::GitHub {
            site: "https://github.com".to_owned(),
            api: "https://api.github.com".to_owned(),
        },
        "google" => open_id("https://accounts.google.com"),
        "gitlab" => open_id("https://gitlab.com"),
        _ => {
            let issuer = required(&variable("ISSUER"))?;
            ensure_secure(&variable("ISSUER"), &issuer)?;
            open_id(&issuer)
        }
    };
    Ok(Provider {
        name: name.to_owned(),
        client_id: required(&variable("CLIENT_ID"))?,
        client_secret: required(&variable("CLIENT_SECRET"))?,
        redirect_url: format!("{public_url}/auth/externe/{name}/retour"),
        protocol,
    })
}

fn open_id(issuer: &str) -> Protocol {
    Protocol::OpenId {
        issuer: issuer.to_owned(),
    }
}

fn required(variable: &str) -> Result<String, String> {
    env::var(variable).map_err(|_| format!("la variable {variable} est obligatoire"))
}

/// HTTPS prouve l'identité du fournisseur. Seul le poste local en est dispensé.
pub(super) fn ensure_secure(variable: &str, address: &str) -> Result<(), String> {
    let is_secure = Url::parse(address).is_ok_and(|url| {
        let is_local = matches!(url.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"));
        url.scheme() == "https" || (url.scheme() == "http" && is_local)
    });
    if is_secure {
        Ok(())
    } else {
        Err(format!("{variable} : adresse https attendue"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exige_https_hors_du_poste_local() {
        for address in [
            "https://exemple.fr",
            "http://localhost:3000",
            "http://127.0.0.1:1",
        ] {
            assert!(ensure_secure("X", address).is_ok(), "{address}");
        }
        for address in [
            "http://exemple.fr",
            "http://localhost.exemple.fr",
            "exemple.fr",
            "ftp://localhost",
        ] {
            assert!(ensure_secure("X", address).is_err(), "{address}");
        }
    }
}
