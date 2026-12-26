//! Mot de passe et double authentification.

use std::sync::Arc;

use askama::Template;
use axum::response::{IntoResponse, Response};
use imbolo_auth::{Accounts, Browser, PasswordChange};
use imbolo_runtime::Result;
use imbolo_runtime::access::{Access, Identity, Routes};
use imbolo_runtime::input::{Form, FormState};
use imbolo_runtime::page::{Frame, Page, again, done};
use serde::Deserialize;

use super::{ACCOUNT, SIGN_IN, Service};

#[derive(Template)]
#[template(path = "mot_de_passe.html")]
struct PasswordPage {
    frame: Frame,
    form: FormState,
    email: String,
    has_second_factor: bool,
}

/// Première étape : la personne confirme son mot de passe.
#[derive(Template)]
#[template(path = "double_authentification.html")]
struct PreparePage {
    frame: Frame,
    form: FormState,
    email: String,
}

/// Deuxième étape : le téléphone lit le code QR.
#[derive(Template)]
#[template(path = "double_authentification_activation.html")]
struct ActivatePage {
    frame: Frame,
    form: FormState,
    /// Vide après un code refusé : le téléphone connaît déjà le secret.
    qr_code: String,
    secret: String,
}

#[derive(Template)]
#[template(path = "codes_de_secours.html")]
struct RecoveryPage {
    frame: Frame,
    codes: Vec<String>,
}

#[derive(Template)]
#[template(path = "double_authentification_retrait.html")]
struct RemovePage {
    frame: Frame,
    form: FormState,
    email: String,
}

/// Ce type contient des mots de passe : il n'est pas affichable.
#[derive(Deserialize)]
struct PasswordForm {
    current: String,
    new: String,
    code: Option<String>,
}

/// Ce type contient un mot de passe : il n'est pas affichable.
#[derive(Deserialize)]
struct ConfirmForm {
    password: String,
}

#[derive(Deserialize)]
struct CodeForm {
    code: String,
}

/// Ce type contient un mot de passe : il n'est pas affichable.
#[derive(Deserialize)]
struct RemoveForm {
    password: String,
    code: String,
}

pub(super) fn routes(accounts: Arc<Accounts>) -> Routes {
    let signed_in = Access::Authenticated;
    Routes::new()
        .page("/mot-de-passe", signed_in, password_page)
        .action("/mot-de-passe", signed_in, change_password)
        .page("/double-authentification", signed_in, prepare_page)
        .action("/double-authentification", signed_in, prepare)
        .action("/double-authentification/activation", signed_in, activate)
        .page("/double-authentification/retrait", signed_in, remove_page)
        .action("/double-authentification/retrait", signed_in, remove)
        .with_state(accounts)
}

async fn password_page(
    accounts: Service,
    frame: Frame,
    identity: Identity,
) -> Result<Page<PasswordPage>> {
    let profile = accounts.profile(identity.id).await?;
    Ok(Page(PasswordPage {
        frame,
        form: FormState::default(),
        email: profile.email,
        has_second_factor: profile.has_second_factor,
    }))
}

async fn change_password(
    accounts: Service,
    frame: Frame,
    browser: Browser,
    identity: Identity,
    Form { state, content }: Form<PasswordForm>,
) -> Result<Response> {
    let changed = match content {
        Ok(PasswordForm { current, new, code }) => {
            let change = PasswordChange { current, new, code };
            accounts
                .replace_password(browser, identity.id, change)
                .await
        }
        Err(error) => Err(error),
    };
    match changed {
        Ok(cookies) => Ok((cookies, done(SIGN_IN, "mot-de-passe")?).into_response()),
        Err(error) => {
            let profile = accounts.profile(identity.id).await?;
            again(state, error, |form| PasswordPage {
                frame,
                form,
                email: profile.email,
                has_second_factor: profile.has_second_factor,
            })
        }
    }
}

async fn prepare_page(
    accounts: Service,
    frame: Frame,
    identity: Identity,
) -> Result<Page<PreparePage>> {
    let email = accounts.profile(identity.id).await?.email;
    let form = FormState::default();
    Ok(Page(PreparePage { frame, form, email }))
}

async fn prepare(
    accounts: Service,
    frame: Frame,
    browser: Browser,
    identity: Identity,
    Form { state, content }: Form<ConfirmForm>,
) -> Result<Response> {
    let prepared = match content {
        Ok(ConfirmForm { password }) => {
            accounts
                .prepare_second_factor(&browser, identity.id, password)
                .await
        }
        Err(error) => Err(error),
    };
    match prepared {
        Ok(enrolment) => Ok(Page(ActivatePage {
            frame,
            form: FormState::default(),
            qr_code: enrolment.qr_code()?,
            secret: enrolment.secret,
        })
        .into_response()),
        Err(error) => {
            let email = accounts.profile(identity.id).await?.email;
            again(state, error, |form| PreparePage { frame, form, email })
        }
    }
}

/// Les codes de secours sont rendus sans redirection : ils ne peuvent pas être relus.
async fn activate(
    accounts: Service,
    frame: Frame,
    browser: Browser,
    identity: Identity,
    Form { state, content }: Form<CodeForm>,
) -> Result<Response> {
    let activated = match content {
        Ok(CodeForm { code }) => {
            accounts
                .activate_second_factor(&browser, identity.id, &code)
                .await
        }
        Err(error) => Err(error),
    };
    match activated {
        Ok(codes) => Ok(Page(RecoveryPage { frame, codes }).into_response()),
        Err(error) => again(state, error, |form| ActivatePage {
            frame,
            form,
            qr_code: String::new(),
            secret: String::new(),
        }),
    }
}

async fn remove_page(
    accounts: Service,
    frame: Frame,
    identity: Identity,
) -> Result<Page<RemovePage>> {
    let email = accounts.profile(identity.id).await?.email;
    let form = FormState::default();
    Ok(Page(RemovePage { frame, form, email }))
}

async fn remove(
    accounts: Service,
    frame: Frame,
    browser: Browser,
    identity: Identity,
    Form { state, content }: Form<RemoveForm>,
) -> Result<Response> {
    let removed = match content {
        Ok(RemoveForm { password, code }) => {
            accounts
                .remove_second_factor(&browser, identity.id, password, code)
                .await
        }
        Err(error) => Err(error),
    };
    match removed {
        Ok(()) => Ok(done(ACCOUNT, "modifie")?.into_response()),
        Err(error) => {
            let email = accounts.profile(identity.id).await?.email;
            again(state, error, |form| RemovePage { frame, form, email })
        }
    }
}
