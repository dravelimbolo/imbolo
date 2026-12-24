//! Échanges avec un fournisseur.

use std::time::Duration;

use imbolo_runtime::{Error, ErrorKind, Result};
use jsonwebtoken::jwk::JwkSet;
use jsonwebtoken::{Algorithm, DecodingKey, Validation, decode, decode_header};
use reqwest::redirect::Policy;
use reqwest::{Client, Url};
use serde::Deserialize;
use serde::de::DeserializeOwned;

use super::config::{Protocol, Provider, ensure_secure};

const TIMEOUT: Duration = Duration::from_secs(10);
/// Signatures asymétriques seulement : un secret partagé permettrait de forger un jeton.
const ALGORITHMS: [Algorithm; 2] = [Algorithm::RS256, Algorithm::ES256];

/// Ce que le fournisseur affirme.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Profile {
    pub(super) subject: String,
    /// Adresse dont le fournisseur a vérifié la propriété.
    pub(super) verified_email: Option<String>,
}

/// Valeurs à usage unique d'une connexion.
pub(super) struct Challenge<'a> {
    pub(super) state: &'a str,
    pub(super) nonce: &'a str,
    /// Empreinte SHA-256 du vérificateur PKCE, en base 64.
    pub(super) code_challenge: &'a str,
}

struct Endpoints {
    authorization: String,
    token: String,
    keys: Option<String>,
}

#[derive(Deserialize)]
struct Discovery {
    issuer: String,
    authorization_endpoint: String,
    token_endpoint: String,
    jwks_uri: String,
}

#[derive(Deserialize)]
struct Tokens {
    access_token: String,
    id_token: Option<String>,
}

#[derive(Deserialize)]
struct Claims {
    sub: String,
    nonce: Option<String>,
    email: Option<String>,
    email_verified: Option<bool>,
}

#[derive(Deserialize)]
struct GitHubUser {
    id: u64,
}

#[derive(Deserialize)]
struct GitHubEmail {
    email: String,
    primary: bool,
    verified: bool,
}

pub(super) fn http_client() -> Result<Client> {
    let builder = Client::builder()
        .timeout(TIMEOUT)
        .redirect(Policy::none())
        .user_agent("fw");
    builder.build().map_err(|error| failure(&error))
}

/// Adresse où envoyer le navigateur.
pub(super) async fn authorization_url(
    http: &Client,
    provider: &Provider,
    challenge: &Challenge<'_>,
) -> Result<String> {
    let endpoints = endpoints(http, provider).await?;
    let scope = match provider.protocol {
        Protocol::OpenId { .. } => "openid email",
        Protocol::GitHub { .. } => "read:user user:email",
    };
    let mut url = Url::parse(&endpoints.authorization).map_err(|error| failure(&error))?;
    url.query_pairs_mut()
        .append_pair("response_type", "code")
        .append_pair("client_id", &provider.client_id)
        .append_pair("redirect_uri", &provider.redirect_url)
        .append_pair("scope", scope)
        .append_pair("state", challenge.state)
        .append_pair("nonce", challenge.nonce)
        .append_pair("code_challenge", challenge.code_challenge)
        .append_pair("code_challenge_method", "S256");
    Ok(url.into())
}

/// Échange le code reçu contre l'identité de la personne.
pub(super) async fn profile(
    http: &Client,
    provider: &Provider,
    code: &str,
    verifier: &str,
    nonce: &str,
) -> Result<Profile> {
    let endpoints = endpoints(http, provider).await?;
    let form = [
        ("grant_type", "authorization_code"),
        ("code", code),
        ("redirect_uri", &provider.redirect_url),
        ("client_id", &provider.client_id),
        ("client_secret", &provider.client_secret),
        ("code_verifier", verifier),
    ];
    let request = http.post(&endpoints.token).form(&form);
    let tokens: Tokens = read(request.header("accept", "application/json")).await?;
    match &provider.protocol {
        Protocol::GitHub { api, .. } => github_profile(http, api, &tokens.access_token).await,
        Protocol::OpenId { issuer } => {
            let token = tokens.id_token.ok_or_else(|| failure(&"id_token absent"))?;
            let keys = endpoints.keys.unwrap_or_default();
            let keys: JwkSet = read(http.get(keys)).await?;
            let claims = verify(&token, &keys, issuer, &provider.client_id)?;
            if claims.nonce.as_deref() != Some(nonce) {
                return Err(failure(&"nonce incorrect"));
            }
            let is_verified = claims.email_verified == Some(true);
            Ok(Profile {
                subject: claims.sub,
                verified_email: claims.email.filter(|_| is_verified),
            })
        }
    }
}

/// Contrôle la signature, l'émetteur, le destinataire et l'expiration.
fn verify(token: &str, keys: &JwkSet, issuer: &str, client_id: &str) -> Result<Claims> {
    let header = decode_header(token).map_err(|error| failure(&error))?;
    if !ALGORITHMS.contains(&header.alg) {
        return Err(failure(&"algorithme de signature refusé"));
    }
    let key = header.kid.as_deref().and_then(|id| keys.find(id));
    let key = key.ok_or_else(|| failure(&"clé de signature inconnue"))?;
    let key = DecodingKey::from_jwk(key).map_err(|error| failure(&error))?;
    let mut validation = Validation::new(header.alg);
    validation.set_issuer(&[issuer]);
    validation.set_audience(&[client_id]);
    validation.set_required_spec_claims(&["exp", "iss", "aud", "sub"]);
    let decoded = decode::<Claims>(token, &key, &validation);
    Ok(decoded.map_err(|error| failure(&error))?.claims)
}

async fn github_profile(http: &Client, api: &str, token: &str) -> Result<Profile> {
    let user: GitHubUser = read(http.get(format!("{api}/user")).bearer_auth(token)).await?;
    let emails = http.get(format!("{api}/user/emails")).bearer_auth(token);
    let emails: Vec<GitHubEmail> = read(emails).await?;
    let email = emails
        .into_iter()
        .find(|email| email.primary && email.verified);
    Ok(Profile {
        subject: user.id.to_string(),
        verified_email: email.map(|email| email.email),
    })
}

async fn endpoints(http: &Client, provider: &Provider) -> Result<Endpoints> {
    let issuer = match &provider.protocol {
        Protocol::OpenId { issuer } => issuer,
        Protocol::GitHub { site, .. } => {
            return Ok(Endpoints {
                authorization: format!("{site}/login/oauth/authorize"),
                token: format!("{site}/login/oauth/access_token"),
                keys: None,
            });
        }
    };
    let address = format!(
        "{}/.well-known/openid-configuration",
        issuer.trim_end_matches('/')
    );
    let found: Discovery = read(http.get(address)).await?;
    if found.issuer != *issuer {
        return Err(failure(&"l'émetteur annoncé est différent"));
    }
    for address in [
        &found.authorization_endpoint,
        &found.token_endpoint,
        &found.jwks_uri,
    ] {
        ensure_secure("fournisseur", address).map_err(|error| failure(&error))?;
    }
    Ok(Endpoints {
        authorization: found.authorization_endpoint,
        token: found.token_endpoint,
        keys: Some(found.jwks_uri),
    })
}

async fn read<T: DeserializeOwned>(request: reqwest::RequestBuilder) -> Result<T> {
    // L'adresse est retirée des erreurs : elle peut contenir un code.
    let failed = |error: reqwest::Error| failure(&error.without_url());
    let response = request.send().await.map_err(failed)?;
    let response = response.error_for_status().map_err(failed)?;
    response.json().await.map_err(failed)
}

/// La cause va au journal. La personne sait seulement que la connexion a échoué.
pub(super) fn failure(cause: &dyn std::fmt::Display) -> Error {
    tracing::error!("connexion externe : {cause}");
    Error::new(
        ErrorKind::Unavailable,
        "la connexion avec ce fournisseur a échoué",
    )
}
