//! URL des comptes.

use std::sync::Arc;

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Redirect, Response};
use imbolo_runtime::access::{Access, Identity, Routes};
use imbolo_runtime::input::{Input, Path, Query};
use imbolo_runtime::page::NO_STORE;
use imbolo_runtime::utoipa::{self, IntoParams, ToSchema};
use imbolo_runtime::{Error, ErrorKind, Result};
use serde::{Deserialize, Serialize};

use crate::browser::{self, Browser, Cookies, PasswordChange};
use crate::{ADMINISTRATOR, Accounts, Enrolment, Preferences, Reason};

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
struct Address {
    email: String,
}

/// Une requête contient un mot de passe : ce type n'est pas affichable.
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
struct Choice {
    /// Valeur de `jeton` dans le lien reçu.
    token: String,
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

/// Langue et fuseau d'une personne. Une valeur absente retire le choix.
#[derive(Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
struct PreferencesBody {
    /// Langue déclarée par le projet, comme `fr`.
    language: Option<String>,
    /// Fuseau, comme `Europe/Paris`.
    zone: Option<String>,
}

impl From<Preferences> for PreferencesBody {
    fn from(Preferences { language, zone }: Preferences) -> Self {
        Self { language, zone }
    }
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
    registration(accounts.sends_messages())
        .post("/connexion", Access::Public, login)
        .accepts::<Login>()
        .returns::<Identity>(StatusCode::OK)
        .post("/deconnexion", Access::Public, logout)
        .answers(StatusCode::NO_CONTENT)
        .get("/moi", Access::Authenticated, me)
        .returns::<Identity>(StatusCode::OK)
        .get("/preferences", Access::Authenticated, preferences)
        .returns::<PreferencesBody>(StatusCode::OK)
        .put("/preferences", Access::Authenticated, set_preferences)
        .accepts::<PreferencesBody>()
        .returns::<PreferencesBody>(StatusCode::OK)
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

/// Avec les messages, l'adresse est confirmée avant la création du compte.
fn registration(sends_messages: bool) -> Routes<Arc<Accounts>> {
    if !sends_messages {
        return Routes::new()
            .post("/inscription", Access::Public, register)
            .accepts::<Credentials>()
            .returns::<Identity>(StatusCode::CREATED);
    }
    Routes::new()
        .post("/inscription", Access::Public, invite)
        .accepts::<Address>()
        .answers(StatusCode::ACCEPTED)
        .post("/mot-de-passe/oubli", Access::Public, forget)
        .accepts::<Address>()
        .answers(StatusCode::ACCEPTED)
        .post("/mot-de-passe/choix", Access::Public, choose)
        .accepts::<Choice>()
        .answers(StatusCode::NO_CONTENT)
}

async fn invite(
    State(accounts): Service,
    browser: Browser,
    Input(Address { email }): Input<Address>,
) -> Result<StatusCode> {
    accounts.invite(&browser, &email, Reason::Registration)?;
    Ok(StatusCode::ACCEPTED)
}

async fn forget(
    State(accounts): Service,
    browser: Browser,
    Input(Address { email }): Input<Address>,
) -> Result<StatusCode> {
    accounts.invite(&browser, &email, Reason::ForgottenPassword)?;
    Ok(StatusCode::ACCEPTED)
}

async fn choose(
    State(accounts): Service,
    Input(Choice { token, password }): Input<Choice>,
) -> Result<StatusCode> {
    accounts.choose_password(&token, password).await?;
    Ok(StatusCode::NO_CONTENT)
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
    browser: Browser,
    Input(Login {
        email,
        password,
        code,
    }): Input<Login>,
) -> Result<(Cookies, Json<Identity>)> {
    let credentials = browser::Credentials {
        email,
        password,
        code,
    };
    let (cookies, identity) = accounts.sign_in(browser, credentials).await?;
    Ok((cookies, Json(identity)))
}

async fn logout(State(accounts): Service, browser: Browser) -> Result<(StatusCode, Cookies)> {
    let cookies = accounts.sign_out(browser).await?;
    Ok((StatusCode::NO_CONTENT, cookies))
}

async fn me(identity: Identity) -> Json<Identity> {
    Json(identity)
}

async fn preferences(
    State(accounts): Service,
    identity: Identity,
) -> Result<Json<PreferencesBody>> {
    let preferences = accounts.preferences(identity.id).await?;
    Ok(Json(preferences.into()))
}

async fn set_preferences(
    State(accounts): Service,
    browser: Browser,
    identity: Identity,
    Input(PreferencesBody { language, zone }): Input<PreferencesBody>,
) -> Result<(Cookies, Json<PreferencesBody>)> {
    let chosen = Preferences { language, zone };
    let saved = accounts.set_preferences(&browser, identity.id, chosen);
    let (cookies, preferences) = saved.await?;
    Ok((cookies, Json(preferences.into())))
}

async fn change_password(
    State(accounts): Service,
    browser: Browser,
    identity: Identity,
    Input(NewPassword { current, new, code }): Input<NewPassword>,
) -> Result<(StatusCode, Cookies)> {
    let change = PasswordChange { current, new, code };
    let changed = accounts.replace_password(browser, identity.id, change);
    Ok((StatusCode::NO_CONTENT, changed.await?))
}

async fn providers(State(accounts): Service) -> Result<Json<Vec<String>>> {
    accounts.provider_names().map(Json)
}

async fn depart(
    State(accounts): Service,
    Path(provider): Path<String>,
) -> Result<(Cookies, Redirect)> {
    let (cookies, url) = accounts.leave(&provider, None).await?;
    Ok((cookies, Redirect::to(&url)))
}

/// Une requête `POST` d'un autre site est refusée : seul le propriétaire peut relier son compte.
async fn link(
    State(accounts): Service,
    Path(provider): Path<String>,
    identity: Identity,
) -> Result<(Cookies, Json<LinkResponse>)> {
    let (cookies, url) = accounts.leave(&provider, Some(identity.id)).await?;
    Ok((cookies, Json(LinkResponse { url })))
}

async fn arrive(
    State(accounts): Service,
    Path(provider): Path<String>,
    Query(Return { code, state }): Query<Return>,
    browser: Browser,
) -> Result<(Cookies, Redirect)> {
    let (Some(code), Some(state)) = (code, state) else {
        return Err(Error::new(ErrorKind::Unauthenticated, "connexion annulée"));
    };
    let arrived = accounts.come_back(browser, &provider, &code, &state);
    Ok((arrived.await?, Redirect::to("/")))
}

async fn enrol(
    State(accounts): Service,
    browser: Browser,
    identity: Identity,
    Input(Password { password }): Input<Password>,
) -> Result<Response> {
    let prepared = accounts.prepare_second_factor(&browser, identity.id, password);
    let Enrolment { secret, url } = prepared.await?;
    Ok((NO_STORE, Json(EnrolmentResponse { secret, url })).into_response())
}

async fn activate(
    State(accounts): Service,
    browser: Browser,
    identity: Identity,
    Input(Code { code }): Input<Code>,
) -> Result<Response> {
    let activated = accounts.activate_second_factor(&browser, identity.id, &code);
    let recovery_codes = activated.await?;
    Ok((NO_STORE, Json(RecoveryCodes { recovery_codes })).into_response())
}

async fn deactivate(
    State(accounts): Service,
    browser: Browser,
    identity: Identity,
    Input(PasswordAndCode { password, code }): Input<PasswordAndCode>,
) -> Result<StatusCode> {
    accounts
        .remove_second_factor(&browser, identity.id, password, code)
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
