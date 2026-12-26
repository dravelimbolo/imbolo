//! Groupes et droits, gérés par un administrateur.
//!
//! Un groupe est un rôle auquel des droits sont attachés.

use imbolo_runtime::access::Identity;
use imbolo_runtime::journal::{Deed, differences, note};
use imbolo_runtime::{Error, ErrorKind, Result};

use crate::accounts::{invalid_field, now, unknown_account};
use crate::administration::is_role;
use crate::journal::{ACCOUNTS, GROUPS};
use crate::{ADMINISTRATOR, Accounts};

/// Droits d'un même élément, comme ceux des produits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Scope {
    /// Titre montré à l'administrateur.
    pub title: &'static str,
    /// Droits exigés par le code, comme `catalogue.produits.voir`.
    pub permissions: &'static [&'static str],
}

/// Groupe et ses droits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Group {
    /// Nom, qui est aussi le rôle de ses membres.
    pub name: String,
    /// Nombre de comptes membres.
    pub members: u64,
    /// Droits reçus par chaque membre.
    pub permissions: Vec<String>,
}

/// Compte vu par un administrateur.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Member {
    /// Adresse électronique.
    pub email: String,
    /// Rôles, et droits de toute origine.
    pub identity: Identity,
    /// Droits accordés à ce compte seul, sans ceux de ses groupes.
    pub direct_permissions: Vec<String>,
}

impl Accounts {
    /// Droits que l'application connaît, donnés par [`crate::Settings::permissions`].
    #[must_use]
    pub fn scopes(&self) -> &'static [Scope] {
        self.settings.permissions
    }

    /// Lit tous les groupes, dans l'ordre alphabétique.
    ///
    /// # Errors
    ///
    /// Renvoie une erreur si la base ne répond pas.
    pub async fn groups(&self) -> Result<Vec<Group>> {
        let groups = self.store.groups().await?.into_iter();
        let groups = groups.map(|(name, members, permissions)| Group {
            name,
            members: members.unsigned_abs(),
            permissions,
        });
        Ok(groups.collect())
    }

    /// Lit un groupe.
    ///
    /// # Errors
    ///
    /// Renvoie [`ErrorKind::NotFound`] si ce groupe n'existe pas.
    pub async fn group(&self, name: &str) -> Result<Group> {
        let mut groups = self.groups().await?.into_iter();
        groups
            .find(|group| group.name == name)
            .ok_or_else(unknown_group)
    }

    /// Crée un groupe. L'appelant vérifie d'abord que la demande vient d'un administrateur.
    ///
    /// Les comptes qui portent déjà ce rôle en deviennent membres.
    ///
    /// # Errors
    ///
    /// Renvoie une erreur si le nom est pris, réservé ou mal écrit, ou si un droit est inconnu.
    pub async fn add_group(&self, name: &str, permissions: Vec<String>) -> Result<Group> {
        if !is_role(name) {
            let message = "s'écrit en minuscules, sans espace ni accent, par exemple redacteurs";
            return Err(invalid_field("name", message.to_owned()));
        }
        if name == ADMINISTRATOR {
            let message = "est réservé : un administrateur a déjà tous les droits";
            return Err(invalid_field("name", message.to_owned()));
        }
        let permissions = self.known(permissions)?;
        let added = self.store.add_group(name, permissions, now()).await;
        added.map_err(|error| match error.kind {
            ErrorKind::Conflict => Error::new(ErrorKind::Conflict, "ce groupe existe déjà"),
            _ => error,
        })?;
        note(Deed::added(GROUPS, name, name));
        self.group(name).await
    }

    /// Remplace les droits d'un groupe. Les sessions ouvertes suivent aussitôt.
    ///
    /// # Errors
    ///
    /// Renvoie une erreur si le groupe ou un droit est inconnu.
    pub async fn set_group_permissions(
        &self,
        name: &str,
        permissions: Vec<String>,
    ) -> Result<Group> {
        let permissions = self.known(permissions)?;
        let before = self.group(name).await?;
        let is_changed = !same(&before.permissions, &permissions);
        let is_found = is_role(name)
            && self
                .store
                .replace_group_permissions(name, permissions)
                .await?;
        if !is_found {
            return Err(unknown_group());
        }
        let fields = differences([("permissions", is_changed)]);
        note(Deed::changed(GROUPS, name, name, &fields));
        self.group(name).await
    }

    /// Supprime un groupe. Ses membres le quittent et perdent ses droits.
    ///
    /// # Errors
    ///
    /// Renvoie [`ErrorKind::NotFound`] si ce groupe n'existe pas.
    pub async fn delete_group(&self, name: &str) -> Result<()> {
        if is_role(name) && self.store.delete_group(name).await? {
            note(Deed::removed(GROUPS, name, name));
            return Ok(());
        }
        Err(unknown_group())
    }

    /// Lit un compte, avec l'origine de ses droits.
    ///
    /// # Errors
    ///
    /// Renvoie [`ErrorKind::NotFound`] si ce compte n'existe pas.
    pub async fn member(&self, id: i64) -> Result<Member> {
        let account = self.store.find(id).await?.ok_or_else(unknown_account)?;
        let mut direct = self.store.direct_permissions(vec![id]).await?;
        Ok(Member {
            email: account.email,
            identity: self.identity(id).await?,
            direct_permissions: direct.remove(&id).unwrap_or_default(),
        })
    }

    /// Remplace les droits accordés à un compte seul.
    ///
    /// # Errors
    ///
    /// Renvoie une erreur si le compte ou un droit est inconnu.
    pub async fn set_permissions(&self, id: i64, permissions: Vec<String>) -> Result<Member> {
        let permissions = self.known(permissions)?;
        let before = self.member(id).await?;
        let is_changed = !same(&before.direct_permissions, &permissions);
        self.store.replace_permissions(id, permissions).await?;
        let fields = differences([("permissions", is_changed)]);
        note(Deed::changed(ACCOUNTS, id, before.email, &fields));
        self.member(id).await
    }

    /// Refuse un droit qu'aucune adresse n'exige : ce serait une faute de frappe.
    fn known(&self, mut permissions: Vec<String>) -> Result<Vec<String>> {
        permissions.sort_unstable();
        permissions.dedup();
        let is_known = |permission: &String| {
            let mut scopes = self.scopes().iter();
            scopes.any(|scope| scope.permissions.contains(&permission.as_str()))
        };
        if permissions.iter().all(is_known) {
            return Ok(permissions);
        }
        let message = "contient un droit inconnu de l'application";
        Err(invalid_field("permissions", message.to_owned()))
    }
}

/// Compare deux listes sans tenir compte de l'ordre.
pub(crate) fn same(one: &[String], other: &[String]) -> bool {
    let sorted = |list: &[String]| {
        let mut list = list.to_vec();
        list.sort_unstable();
        list
    };
    sorted(one) == sorted(other)
}

fn unknown_group() -> Error {
    Error::new(ErrorKind::NotFound, "groupe introuvable")
}
