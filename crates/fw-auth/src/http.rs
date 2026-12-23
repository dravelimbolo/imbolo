//! URL des comptes.

use std::sync::Arc;

use axum::extract::State;
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::{Extension, Json};
use fw_runtime::access::{Access, Identity, Routes, cookie};
use fw_runtime::input::{Input, Path, Query};
use fw_runtime::protection::Client;
use fw_runtime::utoipa::{self, IntoParams, ToSchema};
use fw_runtime::{Error, ErrorKind, Result};
use serde::{Deserialize, Serialize};

use crate::{ADMINISTRATOR, Accounts};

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
        .accepts::<Credentials>()
        .returns::<Identity>(StatusCode::OK)
        .post("/deconnexion", Access::Public, logout)
        .answers(StatusCode::NO_CONTENT)
        .get("/moi", Access::Authenticated, me)
        .returns::<Identity>(StatusCode::OK)
        .put("/mot-de-passe", Access::Authenticated, change_password)
        .accepts::<NewPassword>()
        .answers(StatusCode::NO_CONTENT)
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
    Input(Credentials { email, password }): Input<Credentials>,
) -> Result<Response> {
    let previous = cookie::read(&headers);
    let session = accounts
        .login(&email, password, client.network(), previous)
        .await?;
    let cookie = cookie::open(&session.token, session.seconds);
    with_cookie(cookie, Json(session.identity))
}

async fn logout(State(accounts): Service, headers: HeaderMap) -> Result<Response> {
    if let Some(token) = cookie::read(&headers) {
        accounts.logout(&token).await?;
    }
    with_cookie(cookie::close(), StatusCode::NO_CONTENT)
}

async fn me(identity: Identity) -> Json<Identity> {
    Json(identity)
}

async fn change_password(
    State(accounts): Service,
    Extension(client): Extension<Client>,
    identity: Identity,
    Input(NewPassword { current, new }): Input<NewPassword>,
) -> Result<Response> {
    let changed = accounts.change_password(identity.id, current, new, client.network());
    changed.await?;
    with_cookie(cookie::close(), StatusCode::NO_CONTENT)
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

/// Une réponse liée à une session ne doit rester dans aucun cache.
fn with_cookie(cookie: Option<HeaderValue>, response: impl IntoResponse) -> Result<Response> {
    let cookie = cookie.ok_or_else(|| Error::new(ErrorKind::Internal, "erreur interne"))?;
    let no_store = HeaderValue::from_static("no-store");
    let headers = [
        (header::SET_COOKIE, cookie),
        (header::CACHE_CONTROL, no_store),
    ];
    Ok((headers, response).into_response())
}
