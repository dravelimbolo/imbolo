//! Journal des actions faites par les personnes connectées.
//!
//! Le contrôle d'accès de chaque adresse l'écrit après une action réussie : voir
//! [`imbolo_runtime::journal`]. Il aide à comprendre ce qui a changé. Ce n'est pas une preuve :
//! une personne qui écrit dans la base peut aussi le modifier.

use imbolo_runtime::access::{ADMINISTRATOR, Identity};
pub use imbolo_runtime::journal::{Action, Deed};
use imbolo_runtime::{Error, ErrorKind, Result};

use crate::accounts::{now, unknown_account};
use crate::{Accounts, MAXIMUM_PAGE};

/// Ressource des comptes dans le journal.
pub(crate) const ACCOUNTS: &str = "auth.comptes";
/// Ressource des groupes dans le journal.
pub(crate) const GROUPS: &str = "auth.groupes";
const MAXIMUM_NAME: usize = 190;
const MAXIMUM_FIELDS: usize = 100;
/// Longueur de la colonne qui réunit les noms des champs.
const FIELDS_LENGTH: usize = 2000;

/// Action enregistrée.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// Numéro, donné par la base.
    pub id: i64,
    /// Moment, en secondes depuis 1970.
    pub at: i64,
    /// Adresse de la personne à ce moment.
    pub email: String,
    /// Ce qui a été fait.
    pub action: Action,
    /// Nom de la ressource, comme `catalogue.produits`.
    pub resource: String,
    /// Identifiant de l'élément, vide s'il n'est pas connu.
    pub element: String,
    /// Nom de l'élément à ce moment, vide s'il n'est pas connu.
    pub title: String,
    /// Noms des champs changés, sans leurs valeurs.
    pub fields: Vec<String>,
}

/// Actions cherchées. Un critère absent les garde toutes.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Filter {
    /// Texte du nom de l'élément ou de l'adresse de la personne.
    pub search: String,
    /// Ressource exacte.
    pub resource: Option<String>,
    /// Identifiant exact.
    pub element: Option<String>,
    /// Une seule sorte d'action.
    pub action: Option<Action>,
    /// Compte de l'auteur.
    pub author: Option<i64>,
}

impl Accounts {
    /// Enregistre une action de `author` et oublie celles plus vieilles que [`Settings::journal`].
    ///
    /// [`Settings::journal`]: crate::Settings::journal
    ///
    /// # Errors
    ///
    /// Renvoie une erreur si une valeur est mal écrite ou si la base ne répond pas.
    pub async fn note(&self, author: i64, deed: Deed) -> Result<()> {
        let account = self.store.find(author).await?.ok_or_else(unknown_account)?;
        let is_name = |text: &String| !text.is_empty() && text.len() <= MAXIMUM_NAME;
        let is_field = |text: &String| is_name(text) && !text.contains(',');
        let length: usize = deed.fields.iter().map(|field| field.len() + 1).sum();
        let is_clear = is_name(&deed.resource)
            && deed.element.len() <= MAXIMUM_NAME
            && deed.fields.len() <= MAXIMUM_FIELDS
            && length <= FIELDS_LENGTH
            && deed.fields.iter().all(is_field);
        if !is_clear {
            return Err(Error::new(ErrorKind::Invalid, "action mal décrite"));
        }
        let now = now();
        let kept = i64::try_from(self.settings.journal.as_secs()).unwrap_or(i64::MAX);
        let entry = Entry {
            id: 0,
            at: now,
            email: account.email,
            action: deed.action,
            resource: deed.resource,
            element: deed.element,
            // Un nom trop long pour la colonne garde son début.
            title: deed.title.chars().take(MAXIMUM_NAME).collect(),
            fields: deed.fields,
        };
        self.store
            .note(entry, author, now.saturating_sub(kept))
            .await
    }

    /// Lit une page du journal, avec le nombre total d'actions. `size` va de 1 à
    /// [`MAXIMUM_PAGE`].
    ///
    /// Un administrateur lit tout. Une autre personne lit ses propres actions, ou celles d'une
    /// ressource dont elle a le droit `voir`. Si tous lisent cette ressource, ce droit n'existe pas :
    /// un autre droit sur elle suffit.
    ///
    /// # Errors
    ///
    /// Renvoie [`ErrorKind::Forbidden`] si la personne ne peut pas lire ces actions.
    pub async fn journal(
        &self,
        reader: &Identity,
        filter: &Filter,
        page: u64,
        size: u64,
    ) -> Result<(u64, Vec<Entry>)> {
        let is_own = filter.author == Some(reader.id);
        let is_allowed = reader.roles.iter().any(|role| role == ADMINISTRATOR)
            || is_own
            || filter
                .resource
                .as_ref()
                .is_some_and(|resource| self.can_follow(reader, resource));
        if !is_allowed {
            return Err(Error::new(ErrorKind::Forbidden, "droit insuffisant"));
        }
        let size = size.clamp(1, MAXIMUM_PAGE);
        self.store.journal(filter, page, size).await
    }

    fn can_follow(&self, reader: &Identity, resource: &str) -> bool {
        let see = format!("{resource}.voir");
        if reader.permissions.contains(&see) {
            return true;
        }
        let scopes = self.settings.permissions.iter();
        let known: Vec<_> = scopes
            .flat_map(|scope| scope.permissions)
            .filter(|name| name.rsplit_once('.').is_some_and(|(of, _)| of == resource))
            .collect();
        !known.contains(&&see.as_str())
            && known
                .iter()
                .any(|name| reader.permissions.iter().any(|own| own == **name))
    }
}
