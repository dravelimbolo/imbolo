//! Stockage des comptes, des groupes et des sessions.

mod account;
mod external;
mod group;
mod invitation;
mod journal;
mod migration;
mod role;
mod second_factor;
mod session;

use imbolo_data::sea_orm::ActiveValue::Set;
use imbolo_data::sea_orm::sea_query::Expr;
use imbolo_data::sea_orm::{
    ActiveModelTrait, ColumnTrait, DatabaseConnection, DatabaseTransaction, DbErr, EntityTrait,
    PaginatorTrait, QueryFilter, QueryOrder, QuerySelect, TransactionTrait,
};
use imbolo_data::search::containing;
use imbolo_runtime::Result;
use imbolo_runtime::access::ADMINISTRATOR;

pub use migration::migrations;

pub(crate) use account::Model as Account;
pub(crate) use external::flow::Model as Flow;

/// Accès aux tables. Les dates sont en secondes depuis 1970.
pub(crate) struct Store(pub(crate) DatabaseConnection);

#[allow(clippy::needless_pass_by_value)]
fn failed(cause: DbErr) -> imbolo_runtime::Error {
    imbolo_data::error(&cause)
}

impl Store {
    /// Crée un compte et ses rôles ensemble.
    pub(crate) async fn create(
        &self,
        email: &str,
        password_hash: String,
        roles: &[String],
        now: i64,
    ) -> Result<Account> {
        let transaction = self.0.begin().await.map_err(failed)?;
        let account = account::ActiveModel {
            email: Set(email.to_owned()),
            password_hash: Set(password_hash),
            created_at: Set(now),
            ..Default::default()
        };
        let account = account.insert(&transaction).await.map_err(failed)?;
        for name in roles {
            let role = role_row(account.id, name);
            role.insert(&transaction).await.map_err(failed)?;
        }
        transaction.commit().await.map_err(failed)?;
        Ok(account)
    }

    pub(crate) async fn find_by_email(&self, email: &str) -> Result<Option<Account>> {
        let query = account::Entity::find().filter(account::Column::Email.eq(email));
        let found = query.one(&self.0).await.map_err(failed)?;
        // MySQL confond « ß » et « ss », ou « é » et « e » : ce sont deux adresses différentes.
        Ok(found.filter(|account| account.email == email))
    }

    pub(crate) async fn find(&self, id: i64) -> Result<Option<Account>> {
        account::Entity::find_by_id(id)
            .one(&self.0)
            .await
            .map_err(failed)
    }

    pub(crate) async fn count(&self, search: &str) -> Result<u64> {
        let query = containing(account::Entity::find(), search, [account::Column::Email]);
        query.count(&self.0).await.map_err(failed)
    }

    pub(crate) async fn list(&self, search: &str, page: u64, size: u64) -> Result<Vec<Account>> {
        let query = containing(account::Entity::find(), search, [account::Column::Email]);
        let query = query.order_by_asc(account::Column::Id);
        // La base refuse un décalage plus grand que son plus grand entier.
        let offset = page.saturating_mul(size).min(i64::MAX.unsigned_abs());
        let query = query.offset(offset).limit(size);
        query.all(&self.0).await.map_err(failed)
    }

    pub(crate) async fn roles(&self, account_id: i64) -> Result<Vec<String>> {
        let query = role::Entity::find()
            .filter(role::Column::AccountId.eq(account_id))
            .order_by_asc(role::Column::Name);
        let rows = query.all(&self.0).await.map_err(failed)?;
        Ok(rows.into_iter().map(|row| row.name).collect())
    }

    pub(crate) async fn replace_roles(&self, account_id: i64, names: &[String]) -> Result<()> {
        let transaction = self.0.begin().await.map_err(failed)?;
        let previous = role::Entity::delete_many().filter(role::Column::AccountId.eq(account_id));
        previous.exec(&transaction).await.map_err(failed)?;
        for name in names {
            let role = role_row(account_id, name);
            role.insert(&transaction).await.map_err(failed)?;
        }
        transaction.commit().await.map_err(failed)
    }

    pub(crate) async fn set_preferences(
        &self,
        id: i64,
        language: Option<String>,
        zone: Option<String>,
    ) -> Result<()> {
        let account = account::ActiveModel {
            id: Set(id),
            language: Set(language),
            zone: Set(zone),
            ..Default::default()
        };
        account.update(&self.0).await.map(|_| ()).map_err(failed)
    }

    /// Supprime un compte, ses droits, ses sessions et ses liens. Rend `false` s'il manque, ou
    /// s'il ne resterait aucun administrateur.
    ///
    /// Les administrateurs restent verrouillés jusqu'à la fin : deux d'entre eux ne peuvent pas
    /// se supprimer l'un l'autre au même moment.
    pub(crate) async fn delete(&self, account: &Account) -> Result<bool> {
        let transaction = self.0.begin().await.map_err(failed)?;
        let administrators = role::Entity::find()
            .filter(role::Column::Name.eq(ADMINISTRATOR))
            .order_by_asc(role::Column::AccountId)
            .lock_exclusive();
        let administrators = administrators.all(&transaction).await.map_err(failed)?;
        if administrators
            .iter()
            .all(|row| row.account_id == account.id)
        {
            return Ok(false);
        }
        invitation::forget(&transaction, &account.email).await?;
        // Les autres tables désignent le compte : la base retire leurs lignes avec lui.
        let deleted = account::Entity::delete_by_id(account.id).exec(&transaction);
        if deleted.await.map_err(failed)?.rows_affected == 0 {
            return Ok(false);
        }
        transaction.commit().await.map_err(failed)?;
        Ok(true)
    }

    /// Change le mot de passe, ferme toutes les sessions et annule les liaisons commencées.
    ///
    /// `verified` est l'ancienne empreinte, si elle vient d'être vérifiée. Rend `false` si une
    /// autre demande l'a remplacée entre-temps.
    pub(crate) async fn replace_password(
        &self,
        id: i64,
        password_hash: String,
        verified: Option<&str>,
    ) -> Result<bool> {
        let transaction = self.0.begin().await.map_err(failed)?;
        if !set_password(&transaction, id, &password_hash, verified).await? {
            return Ok(false);
        }
        external::forget_flows(&transaction, id).await?;
        let sessions = session::Entity::delete_many().filter(session::Column::AccountId.eq(id));
        sessions.exec(&transaction).await.map_err(failed)?;
        transaction.commit().await.map_err(failed)?;
        Ok(true)
    }

    /// Ouvre une session. Rend `false` si `verified` n'est plus l'empreinte du compte.
    ///
    /// Le compte reste verrouillé jusqu'à la fin : un changement de mot de passe simultané passe
    /// avant et refuse la session, ou après et la ferme.
    pub(crate) async fn open_session(
        &self,
        digest: String,
        account_id: i64,
        expires_at: i64,
        verified: Option<&str>,
    ) -> Result<bool> {
        let transaction = self.0.begin().await.map_err(failed)?;
        if let Some(hash) = verified
            && !set_password(&transaction, account_id, hash, verified).await?
        {
            return Ok(false);
        }
        let session = session::ActiveModel {
            digest: Set(digest),
            account_id: Set(account_id),
            expires_at: Set(expires_at),
        };
        session.insert(&transaction).await.map_err(failed)?;
        transaction.commit().await.map_err(failed)?;
        Ok(true)
    }

    pub(crate) async fn session_account(&self, digest: &str, now: i64) -> Result<Option<i64>> {
        let query = session::Entity::find_by_id(digest).filter(session::Column::ExpiresAt.gt(now));
        let found = query.one(&self.0).await.map_err(failed)?;
        Ok(found.map(|session| session.account_id))
    }

    pub(crate) async fn close_session(&self, digest: &str) -> Result<()> {
        let session = session::Entity::delete_by_id(digest).exec(&self.0).await;
        session.map(|_| ()).map_err(failed)
    }

    pub(crate) async fn forget_expired_sessions(&self, now: i64) -> Result<()> {
        let expired = session::Entity::delete_many().filter(session::Column::ExpiresAt.lte(now));
        expired.exec(&self.0).await.map(|_| ()).map_err(failed)
    }
}

/// Écrit l'empreinte, seulement si `expected` est encore la bonne.
async fn set_password(
    transaction: &DatabaseTransaction,
    id: i64,
    hash: &str,
    expected: Option<&str>,
) -> Result<bool> {
    let mut update = account::Entity::update_many()
        .col_expr(account::Column::PasswordHash, Expr::value(hash))
        .filter(account::Column::Id.eq(id));
    if let Some(expected) = expected {
        update = update.filter(account::Column::PasswordHash.eq(expected));
    }
    let updated = update.exec(transaction).await.map_err(failed)?;
    Ok(updated.rows_affected == 1)
}

fn role_row(account_id: i64, name: &str) -> role::ActiveModel {
    role::ActiveModel {
        account_id: Set(account_id),
        name: Set(name.to_owned()),
    }
}
