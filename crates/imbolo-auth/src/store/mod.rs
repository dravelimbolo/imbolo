//! Stockage des comptes, des rôles et des sessions.

mod account;
mod external;
mod invitation;
mod migration;
mod role;
mod second_factor;
mod session;

use imbolo_data::sea_orm::ActiveValue::Set;
use imbolo_data::sea_orm::{
    ActiveModelTrait, ColumnTrait, DatabaseConnection, DbErr, EntityTrait, QueryFilter, QueryOrder,
    QuerySelect, TransactionTrait,
};
use imbolo_runtime::Result;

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
        query.one(&self.0).await.map_err(failed)
    }

    pub(crate) async fn find(&self, id: i64) -> Result<Option<Account>> {
        account::Entity::find_by_id(id)
            .one(&self.0)
            .await
            .map_err(failed)
    }

    pub(crate) async fn list(&self, page: u64, size: u64) -> Result<Vec<Account>> {
        let query = account::Entity::find().order_by_asc(account::Column::Id);
        let query = query.offset(page.saturating_mul(size)).limit(size);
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

    /// Change le mot de passe et ferme toutes les sessions ensemble.
    pub(crate) async fn replace_password(&self, id: i64, password_hash: String) -> Result<()> {
        let transaction = self.0.begin().await.map_err(failed)?;
        let account = account::ActiveModel {
            id: Set(id),
            password_hash: Set(password_hash),
            ..Default::default()
        };
        account.update(&transaction).await.map_err(failed)?;
        let sessions = session::Entity::delete_many().filter(session::Column::AccountId.eq(id));
        sessions.exec(&transaction).await.map_err(failed)?;
        transaction.commit().await.map_err(failed)
    }

    pub(crate) async fn open_session(
        &self,
        digest: String,
        account_id: i64,
        expires_at: i64,
    ) -> Result<()> {
        let session = session::ActiveModel {
            digest: Set(digest),
            account_id: Set(account_id),
            expires_at: Set(expires_at),
        };
        session.insert(&self.0).await.map(|_| ()).map_err(failed)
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

fn role_row(account_id: i64, name: &str) -> role::ActiveModel {
    role::ActiveModel {
        account_id: Set(account_id),
        name: Set(name.to_owned()),
    }
}
