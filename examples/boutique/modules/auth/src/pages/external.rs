//! Fournisseurs externes reliés au compte.

use std::sync::Arc;

use askama::Template;
use axum::extract::State;
use axum::response::{IntoResponse, Response};
use imbolo_auth::{Accounts, Browser, Proof};
use imbolo_runtime::access::{Access, Identity, Routes};
use imbolo_runtime::input::{Form, FormState, Path};
use imbolo_runtime::page::{Frame, Page, again, done};
use imbolo_runtime::{Error, ErrorKind, Result};
use serde::Deserialize;

use super::{ACCOUNT, Service};

/// Une liaison ouvre le compte sans mot de passe : il est donc demandé ici.
#[derive(Template)]
#[template(path = "liaison.html")]
struct LinkPage {
    frame: Frame,
    form: FormState,
    provider: String,
    email: String,
    has_second_factor: bool,
}

#[derive(Template)]
#[template(path = "liaison_depart.html")]
struct DeparturePage {
    frame: Frame,
    provider: String,
    url: String,
}

#[derive(Template)]
#[template(path = "liaison_retrait.html")]
struct UnlinkPage {
    frame: Frame,
    form: FormState,
    provider: String,
    email: String,
    has_second_factor: bool,
}

/// Ce type contient un mot de passe : il n'est pas affichable.
#[derive(Deserialize)]
struct ProofForm {
    password: String,
    code: Option<String>,
}

impl From<ProofForm> for Proof {
    fn from(ProofForm { password, code }: ProofForm) -> Self {
        Self { password, code }
    }
}

pub(super) fn routes(accounts: Arc<Accounts>) -> Routes {
    let signed_in = Access::Authenticated;
    Routes::new()
        .page("/liaison/{provider}", signed_in, link_page)
        .action("/liaison/{provider}", signed_in, link)
        .page("/liaison/{provider}/retrait", signed_in, unlink_page)
        .action("/liaison/{provider}/retrait", signed_in, unlink)
        .with_state(accounts)
}

/// Refuse un nom absent de la liste : il serait affiché dans la page.
fn known(names: &[String], provider: &str) -> Result<()> {
    if names.iter().any(|name| name == provider) {
        return Ok(());
    }
    Err(Error::new(ErrorKind::NotFound, "fournisseur inconnu"))
}

async fn link_page(
    State(accounts): Service,
    Path(provider): Path<String>,
    frame: Frame,
    identity: Identity,
) -> Result<Page<LinkPage>> {
    known(&accounts.provider_names()?, &provider)?;
    let profile = accounts.profile(identity.id).await?;
    Ok(Page(LinkPage {
        frame,
        form: FormState::default(),
        provider,
        email: profile.email,
        has_second_factor: profile.has_second_factor,
    }))
}

/// Les navigateurs refusent qu'un formulaire mène à un autre site : la personne suit un lien.
async fn link(
    State(accounts): Service,
    Path(provider): Path<String>,
    frame: Frame,
    browser: Browser,
    identity: Identity,
    Form { state, content }: Form<ProofForm>,
) -> Result<Response> {
    known(&accounts.provider_names()?, &provider)?;
    let linked = match content {
        Ok(proof) => {
            accounts
                .link(&browser, identity.id, &provider, proof.into())
                .await
        }
        Err(error) => Err(error),
    };
    match linked {
        Ok((cookies, url)) => {
            let page = DeparturePage {
                frame,
                provider,
                url,
            };
            Ok((cookies, Page(page)).into_response())
        }
        Err(error) => {
            let profile = accounts.profile(identity.id).await?;
            again(state, error, |form| LinkPage {
                frame,
                form,
                provider,
                email: profile.email,
                has_second_factor: profile.has_second_factor,
            })
        }
    }
}

async fn unlink_page(
    State(accounts): Service,
    Path(provider): Path<String>,
    frame: Frame,
    identity: Identity,
) -> Result<Page<UnlinkPage>> {
    known(&accounts.linked_providers(identity.id).await?, &provider)?;
    let profile = accounts.profile(identity.id).await?;
    Ok(Page(UnlinkPage {
        frame,
        form: FormState::default(),
        provider,
        email: profile.email,
        has_second_factor: profile.has_second_factor,
    }))
}

async fn unlink(
    State(accounts): Service,
    Path(provider): Path<String>,
    frame: Frame,
    browser: Browser,
    identity: Identity,
    Form { state, content }: Form<ProofForm>,
) -> Result<Response> {
    known(&accounts.linked_providers(identity.id).await?, &provider)?;
    let unlinked = match content {
        Ok(proof) => {
            accounts
                .unlink(&browser, identity.id, &provider, proof.into())
                .await
        }
        Err(error) => Err(error),
    };
    match unlinked {
        Ok(()) => Ok(done(ACCOUNT, "modifie")?.into_response()),
        Err(error) => {
            let profile = accounts.profile(identity.id).await?;
            again(state, error, |form| UnlinkPage {
                frame,
                form,
                provider,
                email: profile.email,
                has_second_factor: profile.has_second_factor,
            })
        }
    }
}
