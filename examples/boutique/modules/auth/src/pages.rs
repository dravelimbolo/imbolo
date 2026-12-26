//! Pages des comptes. Mots de passe, sessions et limites restent dans `imbolo-auth`.

mod external;
mod messages;
mod preferences;
mod security;

use std::sync::Arc;

use askama::Template;
use axum::extract::State;
use axum::response::{IntoResponse, Redirect, Response};
use imbolo_auth::{Accounts, Browser, Cookies, Credentials, Profile, Reason};
use imbolo_runtime::Result;
use imbolo_runtime::access::{Access, Identity, Routes};
use imbolo_runtime::input::{Form, FormState, Query};
use imbolo_runtime::page::{Frame, Page, again, go_to, local};
use serde::Deserialize;

pub(crate) const SIGN_IN: &str = "/auth/pages/connexion";
const ACCOUNT: &str = "/auth/pages/compte";
const HOME: &str = "/";

type Service = State<Arc<Accounts>>;

#[derive(Template)]
#[template(path = "connexion.html")]
struct SignInPage {
    frame: Frame,
    form: FormState,
    providers: Vec<String>,
    sends_messages: bool,
    /// Vrai si chacun peut créer son compte.
    is_open: bool,
}

#[derive(Template)]
#[template(path = "inscription.html")]
struct SignUpPage {
    frame: Frame,
    form: FormState,
    sends_messages: bool,
}

#[derive(Template)]
#[template(path = "compte.html")]
struct AccountPage {
    frame: Frame,
    profile: Profile,
    /// Fournisseurs déjà reliés.
    linked: Vec<String>,
    /// Fournisseurs encore à relier.
    providers: Vec<String>,
}

/// Page à ouvrir après la connexion.
#[derive(Deserialize)]
struct Next {
    #[serde(default)]
    suite: String,
}

/// Ce type contient un mot de passe : il n'est pas affichable.
#[derive(Deserialize)]
struct SignInForm {
    email: String,
    password: String,
    code: Option<String>,
    suite: Option<String>,
}

/// Ce type contient un mot de passe : il n'est pas affichable.
#[derive(Deserialize)]
struct SignUpForm {
    email: String,
    /// Absent si l'adresse est d'abord confirmée par un message.
    password: Option<String>,
}

pub fn routes(accounts: Arc<Accounts>) -> Routes {
    let pages = Routes::new()
        .page("/connexion", Access::Public, sign_in_page)
        .action("/connexion", Access::Public, sign_in)
        .page("/inscription", Access::Public, sign_up_page)
        .action("/inscription", Access::Public, sign_up)
        .action("/deconnexion", Access::Public, sign_out)
        .page("/compte", Access::Authenticated, account)
        .with_state(Arc::clone(&accounts));
    let pages = pages.merge(security::routes(Arc::clone(&accounts)));
    let pages = pages.merge(external::routes(Arc::clone(&accounts)));
    let pages = pages.merge(preferences::routes(Arc::clone(&accounts)));
    Routes::new().nest("/pages", pages.merge(messages::routes(accounts)))
}

async fn sign_in_page(
    State(accounts): Service,
    frame: Frame,
    Query(Next { suite }): Query<Next>,
) -> Result<Page<SignInPage>> {
    Ok(Page(SignInPage {
        frame,
        form: FormState::filled([("suite", suite)]),
        providers: accounts.provider_names()?,
        sends_messages: accounts.sends_messages(),
        is_open: accounts.is_open(),
    }))
}

async fn sign_in(
    State(accounts): Service,
    frame: Frame,
    browser: Browser,
    Form { state, content }: Form<SignInForm>,
) -> Result<Response> {
    let opened = match content {
        Ok(SignInForm {
            email,
            password,
            code,
            suite,
        }) => {
            let credentials = Credentials {
                email,
                password,
                code,
            };
            let opened = accounts.sign_in(browser, credentials).await;
            opened.map(|(cookies, _)| (cookies, suite.unwrap_or_default()))
        }
        Err(error) => Err(error),
    };
    match opened {
        // Une adresse extérieure, glissée dans un lien, est ignorée.
        Ok((cookies, next)) => {
            let next = local(&next).unwrap_or(HOME);
            Ok((cookies, Redirect::to(next)).into_response())
        }
        Err(error) => {
            let providers = accounts.provider_names()?;
            again(state, error, |form| SignInPage {
                frame,
                form,
                providers,
                sends_messages: accounts.sends_messages(),
                is_open: accounts.is_open(),
            })
        }
    }
}

async fn sign_up_page(State(accounts): Service, frame: Frame) -> Result<Page<SignUpPage>> {
    accounts.ensure_open()?;
    Ok(Page(SignUpPage {
        frame,
        form: FormState::default(),
        sends_messages: accounts.sends_messages(),
    }))
}

async fn sign_up(
    State(accounts): Service,
    frame: Frame,
    browser: Browser,
    Form { state, content }: Form<SignUpForm>,
) -> Result<Response> {
    accounts.ensure_open()?;
    let created = match content {
        Ok(SignUpForm { email, .. }) if accounts.sends_messages() => {
            messages::invite(&accounts, &browser, &email, Reason::Registration)
        }
        Ok(SignUpForm { email, password }) => {
            create(&accounts, browser, email, password.unwrap_or_default()).await
        }
        Err(error) => Err(error),
    };
    created.or_else(|error| {
        again(state, error, |form| SignUpPage {
            frame,
            form,
            sends_messages: accounts.sends_messages(),
        })
    })
}

/// Crée le compte, puis ouvre une session avec les valeurs qui viennent d'être acceptées.
async fn create(
    accounts: &Accounts,
    browser: Browser,
    email: String,
    password: String,
) -> Result<Response> {
    accounts
        .register(&browser, &email, password.clone())
        .await?;
    let credentials = Credentials {
        email,
        password,
        code: None,
    };
    let (cookies, _) = accounts.sign_in(browser, credentials).await?;
    Ok((cookies, go_to(HOME)?).into_response())
}

async fn sign_out(State(accounts): Service, browser: Browser) -> Result<(Cookies, Redirect)> {
    Ok((accounts.sign_out(browser).await?, go_to(SIGN_IN)?))
}

async fn account(
    State(accounts): Service,
    frame: Frame,
    identity: Identity,
) -> Result<Page<AccountPage>> {
    let linked = accounts.linked_providers(identity.id).await?;
    let mut providers = accounts.provider_names()?;
    providers.retain(|provider| !linked.contains(provider));
    Ok(Page(AccountPage {
        frame,
        profile: accounts.profile(identity.id).await?,
        linked,
        providers,
    }))
}
