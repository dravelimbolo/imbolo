//! URL des comptes.

use std::sync::Arc;

use axum::extract::State;
use axum::http::{HeaderMap, HeaderName, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Redirect, Response};
use axum::{Extension, Json};
use fw_runtime::access::{Access, Identity, Routes, cookie};
use fw_runtime::input::{Input, Path, Query};
use fw_runtime::protection::Client;
use fw_runtime::utoipa::{self, IntoParams, ToSchema};
use fw_runtime::{Error, ErrorKind, Result};
use serde::{Deserialize, Serialize};

use crate::{ADMINISTRATOR, Accounts, accounts, external};

const MAXIMUM_PAGE_SIZE: u64 = 100;

type Service = State<Arc<Accounts>>;

/// Une requête contient un mot de passe : ce type n'est pas affichable.
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
struct Credentials {
    email: String,
    password: String,
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
struct NewPassword {
    current: String,
    new: String,
    /// Obligatoire si la double authentification est active.
    code: Option<String>,
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
struct Login {
    email: String,
    password: String,
    /// Obligatoire si la double authentification est active.
    code: Option<String>,
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
struct Password {
    password: String,
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
struct Code {
    code: String,
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
struct PasswordAndCode {
    password: String,
    code: String,
}

/// Paramètres ajoutés par le fournisseur au retour.
#[derive(Deserialize, IntoParams)]
struct Return {
    code: Option<String>,
    state: Option<String>,
}

#[derive(Serialize, ToSchema)]
struct LinkResponse {
    /// Page du fournisseur à ouvrir dans le navigateur.
    url: String,
}

#[derive(Serialize, ToSchema)]
struct EnrolmentResponse {
    /// Secret à saisir si le code QR ne peut pas être lu.
    secret: String,
    /// Adresse à afficher sous forme de code QR.
    url: String,
}

#[derive(Serialize, ToSchema)]
struct RecoveryCodes {
    /// Chaque code remplace une fois le téléphone. Ils ne seront plus affichés.
    recovery_codes: Vec<String>,
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
struct Roles {
    roles: Vec<String>,
}

#[derive(Deserialize, IntoParams)]
struct Page {
    #[serde(default)]
    page: u64,
}

#[derive(Serialize, ToSchema)]
struct AccountResponse {
    email: String,
    #[serde(flatten)]
    identity: Identity,
}

/// URL d'inscription, de connexion et de gestion des comptes.
pub fn routes(accounts: Arc<Accounts>) -> Routes {
    let administrator = Access::Role(ADMINISTRATOR);
    Routes::new()
        .post("/inscription", Access::Public, register)
        .accepts::<Credentials>()
        .returns::<Identity>(StatusCode::CREATED)
        .post("/connexion", Access::Public, login)
        .accepts::<Login>()
        .returns::<Identity>(StatusCode::OK)
        .post("/deconnexion", Access::Public, logout)
        .answers(StatusCode::NO_CONTENT)
        .get("/moi", Access::Authenticated, me)
        .returns::<Identity>(StatusCode::OK)
        .put("/mot-de-passe", Access::Authenticated, change_password)
        .accepts::<NewPassword>()
        .answers(StatusCode::NO_CONTENT)
        .post("/double-authentification", Access::Authenticated, enrol)
        .accepts::<Password>()
        .returns::<EnrolmentResponse>(StatusCode::OK)
        .post(
            "/double-authentification/activation",
            Access::Authenticated,
            activate,
        )
        .accepts::<Code>()
        .returns::<RecoveryCodes>(StatusCode::OK)
        .post(
            "/double-authentification/retrait",
            Access::Authenticated,
            deactivate,
        )
        .accepts::<PasswordAndCode>()
        .answers(StatusCode::NO_CONTENT)
        .get("/externe", Access::Public, providers)
        .returns_list::<String>(StatusCode::OK)
        .get("/externe/{provider}", Access::Public, depart)
        .answers(StatusCode::SEE_OTHER)
        .post("/externe/{provider}/liaison", Access::Authenticated, link)
        .returns::<LinkResponse>(StatusCode::OK)
        .get("/externe/{provider}/retour", Access::Public, arrive)
        .parameters::<Return>()
        .answers(StatusCode::SEE_OTHER)
        .get("/comptes", administrator, list)
        .parameters::<Page>()
        .returns_list::<AccountResponse>(StatusCode::OK)
        .put("/comptes/{id}/roles", administrator, set_roles)
        .accepts::<Roles>()
        .returns::<Identity>(StatusCode::OK)
        .with_state(accounts)
}

async fn register(
    State(accounts): Service,
    Input(Credentials { email, password }): Input<Credentials>,
) -> Result<(StatusCode, Json<Identity>)> {
    let identity = accounts.register(&email, password).await?;
    Ok((StatusCode::CREATED, Json(identity)))
}

async fn login(
    State(accounts): Service,
    Extension(client): Extension<Client>,
    headers: HeaderMap,
    Input(Login {
        email,
        password,
        code,
    }): Input<Login>,
) -> Result<Response> {
    let previous = cookie::SESSION.read(&headers);
    let credentials = accounts::Credentials {
        email,
        password,
        code,
    };
    let session = accounts
        .login(credentials, client.network(), previous)
        .await?;
    let cookie = cookie::SESSION.open(&session.token, session.seconds);
    with_cookie(cookie, Json(session.identity))
}

async fn logout(State(accounts): Service, headers: HeaderMap) -> Result<Response> {
    if let Some(token) = cookie::SESSION.read(&headers) {
        accounts.logout(&token).await?;
    }
    with_cookie(cookie::SESSION.close(), StatusCode::NO_CONTENT)
}

async fn me(identity: Identity) -> Json<Identity> {
    Json(identity)
}

async fn change_password(
    State(accounts): Service,
    Extension(client): Extension<Client>,
    identity: Identity,
    Input(NewPassword { current, new, code }): Input<NewPassword>,
) -> Result<Response> {
    let changed = accounts.change_password(identity.id, current, new, code, client.network());
    changed.await?;
    with_cookie(cookie::SESSION.close(), StatusCode::NO_CONTENT)
}

async fn providers(State(accounts): Service) -> Result<Json<Vec<String>>> {
    accounts.provider_names().map(Json)
}

async fn depart(State(accounts): Service, Path(provider): Path<String>) -> Result<Response> {
    let departure = accounts.depart(&provider, None).await?;
    let cookie = cookie::SIGN_IN.open(&departure.state, external::FLOW_SECONDS);
    with_cookie(cookie, Redirect::to(&departure.url))
}

/// Une requête `POST` d'un autre site est refusée : seul le propriétaire peut relier son compte.
async fn link(
    State(accounts): Service,
    Path(provider): Path<String>,
    identity: Identity,
) -> Result<Response> {
    let departure = accounts.depart(&provider, Some(identity.id)).await?;
    let cookie = cookie::SIGN_IN.open(&departure.state, external::FLOW_SECONDS);
    with_cookie(cookie, Json(LinkResponse { url: departure.url }))
}

async fn arrive(
    State(accounts): Service,
    Path(provider): Path<String>,
    Query(Return { code, state }): Query<Return>,
    headers: HeaderMap,
) -> Result<Response> {
    let (Some(code), Some(state)) = (code, state) else {
        return Err(Error::new(ErrorKind::Unauthenticated, "connexion annulée"));
    };
    let cookie = cookie::SIGN_IN.read(&headers);
    let session = accounts.arrive(&provider, &code, &state, cookie).await?;
    if let Some(previous) = cookie::SESSION.read(&headers) {
        accounts.logout(&previous).await?;
    }
    let opened = cookie::SESSION.open(&session.token, session.seconds);
    let mut response = with_cookie(opened, Redirect::to("/"))?;
    if let Some(finished) = cookie::SIGN_IN.close() {
        response.headers_mut().append(header::SET_COOKIE, finished);
    }
    Ok(response)
}

async fn enrol(
    State(accounts): Service,
    Extension(client): Extension<Client>,
    identity: Identity,
    Input(Password { password }): Input<Password>,
) -> Result<Response> {
    let enrolment = accounts
        .enrol(identity.id, password, client.network())
        .await?;
    let (secret, url) = (enrolment.secret, enrolment.url);
    Ok((NO_STORE, Json(EnrolmentResponse { secret, url })).into_response())
}

async fn activate(
    State(accounts): Service,
    Extension(client): Extension<Client>,
    identity: Identity,
    Input(Code { code }): Input<Code>,
) -> Result<Response> {
    let recovery_codes = accounts
        .activate(identity.id, &code, client.network())
        .await?;
    Ok((NO_STORE, Json(RecoveryCodes { recovery_codes })).into_response())
}

async fn deactivate(
    State(accounts): Service,
    Extension(client): Extension<Client>,
    identity: Identity,
    Input(PasswordAndCode { password, code }): Input<PasswordAndCode>,
) -> Result<StatusCode> {
    accounts
        .deactivate(identity.id, password, code, client.network())
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn list(
    State(accounts): Service,
    Query(Page { page }): Query<Page>,
) -> Result<Json<Vec<AccountResponse>>> {
    let accounts = accounts.list(page, MAXIMUM_PAGE_SIZE).await?;
    let accounts = accounts.into_iter();
    Ok(Json(
        accounts
            .map(|(email, identity)| AccountResponse { email, identity })
            .collect(),
    ))
}

async fn set_roles(
    State(accounts): Service,
    author: Identity,
    Path(id): Path<i64>,
    Input(Roles { roles }): Input<Roles>,
) -> Result<Json<Identity>> {
    accounts.set_roles(author.id, id, roles).await.map(Json)
}

/// Une réponse liée à une session ou à un secret ne doit rester dans aucun cache.
const NO_STORE: [(HeaderName, HeaderValue); 1] =
    [(header::CACHE_CONTROL, HeaderValue::from_static("no-store"))];

fn with_cookie(cookie: Option<HeaderValue>, response: impl IntoResponse) -> Result<Response> {
    let cookie = cookie.ok_or_else(|| Error::new(ErrorKind::Internal, "erreur interne"))?;
    Ok((NO_STORE, [(header::SET_COOKIE, cookie)], response).into_response())
}
