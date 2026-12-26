//! Gestion des comptes par un administrateur.

use std::env;
use std::sync::Arc;

use imbolo_runtime::access::Identity;
use imbolo_runtime::journal::{Deed, differences, note};
use imbolo_runtime::{Error, ErrorKind, Result};

use crate::accounts::{invalid_field, normalize_email, unknown_account};
use crate::groups::same;
use crate::journal::ACCOUNTS;
use crate::{
    ADMIN_EMAIL_VARIABLE, ADMIN_PASSWORD_VARIABLE, ADMINISTRATOR, Accounts, Browser, Reason, token,
};

/// Nombre de comptes rendus au plus par [`Accounts::list`].
pub const MAXIMUM_PAGE: u64 = 100;
const MAXIMUM_ROLE_LENGTH: usize = 40;

impl Accounts {
    /// Crée le compte d'une autre personne, même si les inscriptions sont fermées.
    ///
    /// Sans mot de passe, la personne reçoit un lien pour choisir le sien. L'appelant vérifie
    /// d'abord que la demande vient d'un administrateur.
    ///
    /// # Errors
    ///
    /// Renvoie une erreur si l'adresse est déjà utilisée, si une valeur est refusée, ou si le
    /// mot de passe manque alors que l'application n'envoie pas de messages.
    pub async fn add(
        self: &Arc<Self>,
        browser: &Browser,
        email: &str,
        password: Option<String>,
    ) -> Result<Identity> {
        let password = password.filter(|password| !password.is_empty());
        if password.is_none() && !self.sends_messages() {
            return Err(invalid_field("password", "est obligatoire".to_owned()));
        }
        let is_invited = password.is_none();
        // Sans mot de passe, une valeur inconnue de tous attend le choix de la personne.
        let password = password.map_or_else(token::random, Ok)?;
        let account = self.create(email, password, &[]).await?;
        note(Deed::added(ACCOUNTS, account.id, &account.email));
        if is_invited {
            self.send_link(browser, account.email, Reason::ForgottenPassword)?;
        }
        self.identity(account.id).await
    }

    /// Compte les comptes dont l'adresse contient ce texte. Un texte vide les compte tous.
    ///
    /// # Errors
    ///
    /// Renvoie une erreur si la base ne répond pas.
    pub async fn count(&self, search: &str) -> Result<u64> {
        self.store.count(search).await
    }

    /// Lit une page de comptes, avec l'adresse de chacun. `size` va de 1 à [`MAXIMUM_PAGE`].
    ///
    /// # Errors
    ///
    /// Renvoie une erreur si la base ne répond pas.
    pub async fn list(
        &self,
        search: &str,
        page: u64,
        size: u64,
    ) -> Result<Vec<(String, Identity)>> {
        let size = size.clamp(1, MAXIMUM_PAGE);
        let accounts = self.store.list(search, page, size).await?;
        let ids: Vec<_> = accounts.iter().map(|account| account.id).collect();
        let identities = self.store.identities(&ids).await?;
        let emails = accounts.into_iter().map(|account| account.email);
        Ok(emails.zip(identities).collect())
    }

    /// Remplace les rôles d'un compte. `author` ne peut pas se retirer l'administration.
    ///
    /// # Errors
    ///
    /// Renvoie une erreur si le compte est inconnu, ou si un rôle est mal écrit.
    pub async fn set_roles(
        &self,
        author: i64,
        id: i64,
        mut roles: Vec<String>,
    ) -> Result<Identity> {
        roles.sort();
        roles.dedup();
        if !roles.iter().all(|role| is_role(role)) {
            return Err(Error::new(
                ErrorKind::Invalid,
                "un rôle s'écrit en minuscules, par exemple redacteur",
            ));
        }
        if author == id && !roles.iter().any(|role| role == ADMINISTRATOR) {
            return Err(Error::new(
                ErrorKind::Conflict,
                "un autre administrateur doit retirer ce rôle",
            ));
        }
        let account = self.store.find(id).await?.ok_or_else(unknown_account)?;
        let is_changed = !same(&self.store.roles(id).await?, &roles);
        self.store.replace_roles(id, &roles).await?;
        let fields = differences([("roles", is_changed)]);
        note(Deed::changed(ACCOUNTS, id, account.email, &fields));
        self.identity(id).await
    }

    /// Supprime le compte d'une autre personne. Ses sessions se ferment aussitôt.
    ///
    /// Les modules qui ont gardé son numéro ne sont pas modifiés.
    ///
    /// # Errors
    ///
    /// Renvoie [`ErrorKind::NotFound`] si le compte est inconnu, et [`ErrorKind::Conflict`] si
    /// c'est celui de `author`, celui de [`ADMIN_EMAIL_VARIABLE`] ou le dernier administrateur.
    pub async fn delete(&self, author: i64, id: i64) -> Result<()> {
        if author == id {
            return Err(Error::new(
                ErrorKind::Conflict,
                "un autre administrateur doit supprimer votre compte",
            ));
        }
        let account = self.store.find(id).await?.ok_or_else(unknown_account)?;
        // L'application le recréerait à son prochain démarrage.
        let named = env::var(ADMIN_EMAIL_VARIABLE).ok();
        let named = named.and_then(|email| normalize_email(&email).ok());
        if named.is_some_and(|email| email == account.email) {
            return Err(Error::new(
                ErrorKind::Conflict,
                "ce compte vient de FW_ADMIN_EMAIL : retirer d'abord cette variable",
            ));
        }
        if self.store.delete(&account).await? {
            note(Deed::removed(ACCOUNTS, id, account.email));
            return Ok(());
        }
        Err(Error::new(
            ErrorKind::Conflict,
            "ce compte n'existe plus, ou c'est le dernier administrateur",
        ))
    }

    /// Crée le premier administrateur. Un compte existant n'est jamais modifié.
    pub(crate) async fn create_administrator(&self) -> Result<()> {
        let variables = (
            env::var(ADMIN_EMAIL_VARIABLE),
            env::var(ADMIN_PASSWORD_VARIABLE),
        );
        let (Ok(email), Ok(password)) = variables else {
            return Ok(());
        };
        let existing = self.store.find_by_email(&normalize_email(&email)?).await?;
        if let Some(account) = existing {
            let roles = self.store.roles(account.id).await?;
            if !roles.iter().any(|role| role == ADMINISTRATOR) {
                tracing::warn!(
                    "{ADMIN_EMAIL_VARIABLE} désigne un compte sans le rôle {ADMINISTRATOR} : aucun administrateur n'est créé"
                );
            }
            return Ok(());
        }
        match self
            .create(&email, password, &[ADMINISTRATOR.to_owned()])
            .await
        {
            // Un autre exemplaire de l'application vient de le créer.
            Err(error) if error.kind == ErrorKind::Conflict => Ok(()),
            created => created.map(|_| ()),
        }
    }
}

pub(crate) fn is_role(text: &str) -> bool {
    let allowed = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_';
    !text.is_empty() && text.len() <= MAXIMUM_ROLE_LENGTH && text.chars().all(allowed)
}
