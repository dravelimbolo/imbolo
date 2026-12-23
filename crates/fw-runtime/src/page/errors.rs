//! Refus et pannes présentés dans une page plutôt qu'en JSON.

use axum::body::Body;
use axum::extract::{Request, State};
use axum::http::{HeaderMap, HeaderValue, Method, StatusCode, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Redirect, Response};

use super::NO_STORE;
use crate::Error;
use crate::language::Language;

/// Longueur au-delà de laquelle l'adresse demandée n'est pas retenue.
const MAXIMUM_RETURN_LENGTH: usize = 1000;

/// Erreur à afficher.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ErrorView {
    /// Code HTTP.
    pub status: u16,
    /// Explication, sans détail interne.
    pub message: String,
    /// Langue de la personne.
    pub language: Option<Language>,
}

/// Pages communes à toute l'application.
#[derive(Clone, Copy)]
pub struct Pages {
    /// Rend la page d'erreur, avec la présentation du projet.
    pub error: fn(&ErrorView) -> String,
    /// Page de connexion, si le projet a des comptes.
    pub sign_in: Option<&'static str>,
}

/// Remplace une erreur par une page, seulement pour un navigateur qui ouvre une adresse.
///
/// Un client de l'API n'annonce pas `text/html` et garde sa réponse en JSON.
pub(crate) async fn present(State(pages): State<Pages>, request: Request, next: Next) -> Response {
    if !accepts_html(request.headers()) {
        return next.run(request).await;
    }
    let is_reading = request.method() == Method::GET;
    let target = request.uri().path_and_query().map(ToString::to_string);
    let language = request.extensions().get::<Language>().cloned();
    let response = next.run(request).await;
    let status = response.status();
    let is_error = status.is_client_error() || status.is_server_error();
    if !is_error || is_html(&response) {
        return response;
    }
    if let Some(sign_in) = pages.sign_in.filter(|_| status == StatusCode::UNAUTHORIZED) {
        let target = target.filter(|_| is_reading);
        return (NO_STORE, Redirect::to(&sign_in_url(sign_in, target))).into_response();
    }
    render(pages, response, language.as_ref())
}

fn accepts_html(headers: &HeaderMap) -> bool {
    let accepted = headers.get_all(header::ACCEPT).iter();
    accepted
        .filter_map(|value| value.to_str().ok())
        .any(|value| value.contains("text/html"))
}

fn is_html(response: &Response) -> bool {
    let kind = response.headers().get(header::CONTENT_TYPE);
    kind.is_some_and(|kind| kind.as_bytes().starts_with(b"text/html"))
}

/// Un formulaire refusé ne peut pas être rejoué : seule une lecture est retenue.
fn sign_in_url(sign_in: &str, target: Option<String>) -> String {
    let target = target.filter(|target| target.len() <= MAXIMUM_RETURN_LENGTH);
    let query = target.and_then(|target| serde_urlencoded::to_string([("suite", target)]).ok());
    query.map_or_else(|| sign_in.to_owned(), |query| format!("{sign_in}?{query}"))
}

/// Garde les autres en-têtes, comme le délai avant un nouvel essai.
fn render(pages: Pages, response: Response, language: Option<&Language>) -> Response {
    let (mut parts, _) = response.into_parts();
    let message = parts.extensions.get::<Error>().map_or_else(
        || {
            let message = usual_message(parts.status);
            language.map_or_else(
                || message.to_owned(),
                |language| language.translate(message).into_owned(),
            )
        },
        |error| error.message.clone(),
    );
    let view = ErrorView {
        status: parts.status.as_u16(),
        message,
        language: language.cloned(),
    };
    parts.headers.remove(header::CONTENT_LENGTH);
    parts.headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/html; charset=utf-8"),
    );
    parts.headers.extend(NO_STORE);
    Response::from_parts(parts, Body::from((pages.error)(&view)))
}

/// Explication d'une erreur qui ne vient pas du code de l'application.
fn usual_message(status: StatusCode) -> &'static str {
    match status {
        StatusCode::NOT_FOUND => "cette adresse n'existe pas",
        StatusCode::METHOD_NOT_ALLOWED => "cette action n'existe pas à cette adresse",
        StatusCode::PAYLOAD_TOO_LARGE => "le contenu envoyé est trop volumineux",
        StatusCode::UNAUTHORIZED => "connexion requise",
        _ => "la demande n'a pas pu être traitée",
    }
}
