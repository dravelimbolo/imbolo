//! Pages ouvertes par un message : confirmation d'adresse et mot de passe oublié.

use std::sync::Arc;

use askama::Template;
use axum::response::{IntoResponse, Response};
use imbolo_auth::{Accounts, Browser, Reason};
use imbolo_runtime::access::{Access, Routes};
use imbolo_runtime::input::{Form, FormState, Query};
use imbolo_runtime::page::{Frame, Page, again, done, go_to};
use imbolo_runtime::{ErrorKind, Result};
use serde::Deserialize;

use super::{SIGN_IN, Service};

const SENT: &str = "/auth/pages/message-envoye";

#[derive(Template)]
#[template(path = "mot_de_passe_oublie.html")]
struct ForgottenPage {
    frame: Frame,
    form: FormState,
}

#[derive(Template)]
#[template(path = "message_envoye.html")]
struct SentPage {
    frame: Frame,
    is_open: bool,
}

#[derive(Template)]
#[template(path = "mot_de_passe_choix.html")]
struct ChoicePage {
    frame: Frame,
    form: FormState,
    /// Vide si le lien ne fonctionne plus.
    email: String,
    token: String,
    /// Vrai si chacun peut créer son compte.
    is_open: bool,
}

/// Jeton placé dans le lien.
#[derive(Deserialize)]
struct Link {
    #[serde(default)]
    jeton: String,
}

#[derive(Deserialize)]
struct AddressForm {
    email: String,
}

/// Ce type contient un mot de passe : il n'est pas affichable.
#[derive(Deserialize)]
struct ChoiceForm {
    token: String,
    password: String,
}

pub(super) fn routes(accounts: Arc<Accounts>) -> Routes {
    if !accounts.sends_messages() {
        return Routes::new();
    }
    Routes::new()
        .page("/message-envoye", Access::Public, sent_page)
        .page("/mot-de-passe/oubli", Access::Public, forgotten_page)
        .action("/mot-de-passe/oubli", Access::Public, forget)
        .page("/mot-de-passe/choix", Access::Public, choice_page)
        .action("/mot-de-passe/choix", Access::Public, choose)
        .with_state(accounts)
}

/// Demande un lien. La réponse ne dit jamais si un compte existe.
pub(super) fn invite(
    accounts: &Arc<Accounts>,
    browser: &Browser,
    email: &str,
    reason: Reason,
) -> Result<Response> {
    accounts.invite(browser, email, reason)?;
    Ok(go_to(SENT)?.into_response())
}

async fn sent_page(accounts: Service, frame: Frame) -> Page<SentPage> {
    let is_open = accounts.is_open();
    Page(SentPage { frame, is_open })
}

async fn forgotten_page(frame: Frame) -> Page<ForgottenPage> {
    let form = FormState::default();
    Page(ForgottenPage { frame, form })
}

async fn forget(
    accounts: Service,
    frame: Frame,
    browser: Browser,
    Form { state, content }: Form<AddressForm>,
) -> Result<Response> {
    let asked = content.and_then(|AddressForm { email }| {
        invite(&accounts, &browser, &email, Reason::ForgottenPassword)
    });
    asked.or_else(|error| again(state, error, |form| ForgottenPage { frame, form }))
}

/// Ouvrir le lien n'utilise pas le jeton : un antivirus peut l'ouvrir avant la personne.
async fn choice_page(
    accounts: Service,
    frame: Frame,
    Query(Link { jeton: token }): Query<Link>,
) -> Result<Page<ChoicePage>> {
    Ok(Page(ChoicePage {
        frame,
        form: FormState::default(),
        email: email(&accounts, &token).await?,
        token,
        is_open: accounts.is_open(),
    }))
}

async fn email(accounts: &Accounts, token: &str) -> Result<String> {
    match accounts.invited(token).await {
        Err(error) if error.kind == ErrorKind::NotFound => Ok(String::new()),
        found => found,
    }
}

async fn choose(
    accounts: Service,
    frame: Frame,
    Form { state, content }: Form<ChoiceForm>,
) -> Result<Response> {
    let token = state.value("token").to_owned();
    let chosen = match content {
        Ok(ChoiceForm { token, password }) => accounts.choose_password(&token, password).await,
        Err(error) => Err(error),
    };
    match chosen {
        Ok(()) => Ok(done(SIGN_IN, "mot-de-passe")?.into_response()),
        Err(error) => {
            let email = email(&accounts, &token).await?;
            again(state, error, |form| ChoicePage {
                frame,
                form,
                email,
                token,
                is_open: accounts.is_open(),
            })
        }
    }
}
