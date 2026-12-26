//! Langue et fuseau de la personne.

use std::sync::Arc;

use askama::Template;
use axum::response::{IntoResponse, Response};
use imbolo_auth::{Accounts, Browser, Preferences};
use imbolo_runtime::Result;
use imbolo_runtime::access::{Access, Identity, Routes};
use imbolo_runtime::input::{Form, FormState};
use imbolo_runtime::language::Language;
use imbolo_runtime::page::{Frame, Page, again, done};
use imbolo_runtime::time::Zone;
use serde::Deserialize;

use super::{ACCOUNT, Service};

#[derive(Template)]
#[template(path = "preferences.html")]
struct PreferencesPage {
    frame: Frame,
    form: FormState,
    /// Vide si le projet n'a qu'une langue.
    languages: Vec<Language>,
    zones: Vec<String>,
}

#[derive(Deserialize)]
struct PreferencesForm {
    language: Option<String>,
    zone: Option<String>,
}

pub(super) fn routes(accounts: Arc<Accounts>) -> Routes {
    Routes::new()
        .page("/preferences", Access::Authenticated, page)
        .action("/preferences", Access::Authenticated, save)
        .with_state(accounts)
}

async fn page(
    accounts: Service,
    frame: Frame,
    browser: Browser,
    identity: Identity,
) -> Result<Page<PreferencesPage>> {
    let Preferences { language, zone } = accounts.preferences(identity.id).await?;
    let form = FormState::filled([
        ("language", language.unwrap_or_default()),
        ("zone", zone.unwrap_or_default()),
    ]);
    Ok(Page(PreferencesPage {
        frame,
        form,
        languages: browser.languages(),
        zones: Zone::names(),
    }))
}

async fn save(
    accounts: Service,
    frame: Frame,
    browser: Browser,
    identity: Identity,
    Form { state, content }: Form<PreferencesForm>,
) -> Result<Response> {
    let saved = match content {
        Ok(PreferencesForm { language, zone }) => {
            let chosen = Preferences { language, zone };
            accounts
                .set_preferences(&browser, identity.id, chosen)
                .await
        }
        Err(error) => Err(error),
    };
    match saved {
        Ok((cookies, _)) => Ok((cookies, done(ACCOUNT, "modifie")?).into_response()),
        Err(error) => again(state, error, |form| PreferencesPage {
            frame,
            form,
            languages: browser.languages(),
            zones: Zone::names(),
        }),
    }
}
