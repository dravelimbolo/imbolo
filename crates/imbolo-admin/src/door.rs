//! Entrée de l'espace : connexion, déconnexion et refus.

use askama::Template;
use axum::extract::{Query, Request, State};
use axum::http::{HeaderMap, HeaderValue, Method, StatusCode, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Redirect, Response};
use axum::{Form, RequestPartsExt};
use imbolo_runtime::access::{Access, Routes};
use imbolo_runtime::input::FormState;
use imbolo_runtime::page::{Frame, Page, Sent, Visit, again, done, local};
use imbolo_runtime::{Error, ErrorKind, Result};

use crate::shell::is_light;
use crate::{Admin, OPEN, PATH, PERMISSION};

const SIGN_IN: &str = "/administration/connexion";
/// Page à ouvrir après la connexion.
const NEXT: &str = "suite";
/// Champs attendus par l'API. Les autres ne lui sont pas transmis.
const CREDENTIALS: [&str; 3] = ["email", "password", "code"];
const MAXIMUM_NEXT: usize = 1000;

/// Ce que partagent les pages sans menu.
struct Door {
    frame: Frame,
    site: &'static str,
    is_light: bool,
}

#[derive(Template)]
#[template(path = "connexion.html")]
struct SignInPage {
    door: Door,
    form: FormState,
    /// Comptes extérieurs acceptés par le projet.
    providers: Vec<String>,
}

#[derive(Template)]
#[template(path = "refus.html")]
struct RefusalPage {
    door: Door,
    title: &'static str,
    message: String,
    /// Une autre personne pourrait ouvrir cette page.
    can_switch: bool,
}

impl Door {
    fn new(admin: &Admin, frame: Frame, headers: &HeaderMap) -> Self {
        Self {
            frame,
            site: admin.0.title,
            is_light: is_light(headers),
        }
    }

    fn with_provider(&self, name: &str) -> String {
        self.frame.t(format!("Continuer avec {name}"))
    }
}

pub(crate) fn routes() -> Routes<Admin> {
    Routes::new()
        .page(SIGN_IN, Access::Public, sign_in_page)
        .action(SIGN_IN, Access::Public, sign_in)
        .action("/administration/deconnexion", Access::Public, sign_out)
        .page("/administration/{*reste}", OPEN, missing)
}

async fn missing() -> Error {
    Error::new(ErrorKind::NotFound, "cette adresse n'existe pas")
}

impl Admin {
    /// Un projet sans compte extérieur n'a pas cette adresse.
    async fn providers(&self, visit: &Visit) -> Vec<String> {
        let answer = self.0.site.read(visit, "/auth/externe").await;
        let names = answer.map(|answer| serde_json::from_value(answer.content));
        names
            .ok()
            .and_then(std::result::Result::ok)
            .unwrap_or_default()
    }
}

async fn sign_in_page(
    State(admin): State<Admin>,
    Query(query): Query<Vec<(String, String)>>,
    headers: HeaderMap,
    visit: Visit,
    frame: Frame,
) -> Response {
    let next = query.into_iter().find(|(name, _)| name == NEXT);
    if frame.can(PERMISSION) {
        return Redirect::to(PATH).into_response();
    }
    Page(SignInPage {
        door: Door::new(&admin, frame, &headers),
        form: FormState::filled(next),
        providers: admin.providers(&visit).await,
    })
    .into_response()
}

async fn sign_in(
    State(admin): State<Admin>,
    headers: HeaderMap,
    visit: Visit,
    frame: Frame,
    Form(fields): Form<Vec<(String, String)>>,
) -> Result<Response> {
    let is_sent = |name: &str| CREDENTIALS.contains(&name);
    let sent: Vec<_> = fields.iter().filter(|(name, _)| is_sent(name)).collect();
    let body = serde_urlencoded::to_string(sent)
        .map_err(|_| Error::new(ErrorKind::Invalid, "formulaire incorrect"))?;
    let site = &admin.0.site;
    let opened = site.send(&visit, Method::POST, "/auth/connexion", Sent::Form(body));
    match opened.await {
        Ok(answer) => {
            let next = fields.iter().find(|(name, _)| name == NEXT);
            // Seule une page de l'espace est acceptée : un lien ne peut pas mener ailleurs.
            let next = next
                .and_then(|(_, path)| local(path))
                .filter(|path| is_inside(path));
            let response = Redirect::to(next.unwrap_or(PATH)).into_response();
            Ok(with_cookies(response, answer.cookies))
        }
        Err(error) => {
            // Le mot de passe n'est jamais réaffiché.
            let kept = fields.into_iter().filter(|(name, _)| name != "password");
            let providers = admin.providers(&visit).await;
            let door = Door::new(&admin, frame, &headers);
            again(FormState::filled(kept), error, |form| SignInPage {
                door,
                form,
                providers,
            })
        }
    }
}

fn is_inside(path: &str) -> bool {
    path.strip_prefix(PATH)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with(['/', '?']))
}

async fn sign_out(State(admin): State<Admin>, visit: Visit) -> Result<Response> {
    let site = &admin.0.site;
    let closed = site.send(&visit, Method::POST, "/auth/deconnexion", Sent::Nothing);
    let cookies = closed.await?.cookies;
    let response = done(SIGN_IN, "deconnecte")?.into_response();
    Ok(with_cookies(response, cookies))
}

fn with_cookies(mut response: Response, cookies: Vec<HeaderValue>) -> Response {
    let cookies = cookies.into_iter();
    let cookies = cookies.map(|cookie| (header::SET_COOKIE, cookie));
    cookies.for_each(|(name, cookie)| {
        response.headers_mut().append(name, cookie);
    });
    response
}

/// Présente un refus dans le style de l'espace, et mène à sa connexion.
pub(crate) async fn present(State(admin): State<Admin>, request: Request, next: Next) -> Response {
    let (mut parts, body) = request.into_parts();
    let accepted = parts.headers.get(header::ACCEPT);
    let is_browser =
        accepted.is_some_and(|kind| kind.to_str().unwrap_or_default().contains("text/html"));
    let Ok(frame) = parts.extract::<Frame>().await;
    let door = Door::new(&admin, frame, &parts.headers);
    let target = parts.uri.path_and_query().map(ToString::to_string);
    let target =
        target.filter(|target| parts.method == Method::GET && target.len() <= MAXIMUM_NEXT);
    let response = next.run(Request::from_parts(parts, body)).await;
    let status = response.status();
    let is_error = status.is_client_error() || status.is_server_error();
    if !is_browser || !is_error || is_page(&response) {
        return response;
    }
    if status == StatusCode::UNAUTHORIZED {
        return Redirect::to(&sign_in_url(target)).into_response();
    }
    let known = response.extensions().get::<Error>();
    let message = known.map_or("la demande n'a pas pu être traitée", |error| {
        &error.message
    });
    let page = RefusalPage {
        title: title(status),
        message: door.frame.t(message),
        can_switch: status == StatusCode::FORBIDDEN,
        door,
    };
    (status, Page(page)).into_response()
}

fn is_page(response: &Response) -> bool {
    let kind = response.headers().get(header::CONTENT_TYPE);
    kind.is_some_and(|kind| kind.as_bytes().starts_with(b"text/html"))
}

fn sign_in_url(target: Option<String>) -> String {
    let query = target.and_then(|target| serde_urlencoded::to_string([(NEXT, target)]).ok());
    query.map_or_else(|| SIGN_IN.to_owned(), |query| format!("{SIGN_IN}?{query}"))
}

fn title(status: StatusCode) -> &'static str {
    match status {
        StatusCode::FORBIDDEN => "Accès refusé",
        StatusCode::NOT_FOUND => "Page introuvable",
        StatusCode::PAYLOAD_TOO_LARGE => "Envoi trop volumineux",
        _ => "Demande impossible",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ne_mene_qu_a_une_page_de_l_espace() {
        for path in [
            "/administration",
            "/administration?q=a",
            "/administration/a/b",
        ] {
            assert!(is_inside(path), "{path}");
        }
        for path in ["/", "/administrationx", "/auth/pages/compte"] {
            assert!(!is_inside(path), "{path}");
        }
    }
}
