//! Tables de la connexion par un fournisseur externe.

use imbolo_data::sea_orm::ActiveValue::Set;
use imbolo_data::sea_orm::{
    ActiveModelTrait, ColumnTrait, DatabaseTransaction, EntityTrait, QueryFilter, QueryOrder,
    TransactionTrait,
};
use imbolo_runtime::Result;

use super::{Account, Store, account, failed};
use crate::token;

mod identity {
    use imbolo_data::sea_orm::{self, entity::prelude::*};

    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
    #[sea_orm(table_name = "auth_external_identities")]
    pub struct Model {
        #[sea_orm(primary_key, auto_increment = false)]
        pub provider: String,
        /// Empreinte de l'identifiant stable donné par le fournisseur.
        ///
        /// Deux identifiants peuvent ne différer que par la casse, que MySQL ignore.
        #[sea_orm(primary_key, auto_increment = false)]
        pub subject: String,
        pub account_id: i64,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

pub(crate) mod flow {
    use imbolo_data::sea_orm::{self, entity::prelude::*};

    /// Connexion commencée, en attente du retour du fournisseur.
    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
    #[sea_orm(table_name = "auth_external_flows")]
    pub struct Model {
        #[sea_orm(primary_key, auto_increment = false)]
        pub digest: String,
        pub provider: String,
        pub nonce: String,
        pub verifier: String,
        /// Compte à relier, si la personne était déjà connectée.
        pub account_id: Option<i64>,
        pub expires_at: i64,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

fn row(provider: &str, subject: &str, account_id: i64) -> identity::ActiveModel {
    identity::ActiveModel {
        provider: Set(provider.to_owned()),
        subject: Set(token::digest(subject)),
        account_id: Set(account_id),
    }
}

/// Annule les liaisons commencées par un compte et pas encore terminées.
pub(super) async fn forget_flows(transaction: &DatabaseTransaction, account_id: i64) -> Result<()> {
    let flows = flow::Entity::delete_many().filter(flow::Column::AccountId.eq(account_id));
    flows.exec(transaction).await.map(|_| ()).map_err(failed)
}

impl Store {
    pub(crate) async fn begin_flow(&self, flow: flow::Model, now: i64) -> Result<()> {
        let expired = flow::Entity::delete_many().filter(flow::Column::ExpiresAt.lte(now));
        expired.exec(&self.0).await.map_err(failed)?;
        let flow = flow::ActiveModel {
            digest: Set(flow.digest),
            provider: Set(flow.provider),
            nonce: Set(flow.nonce),
            verifier: Set(flow.verifier),
            account_id: Set(flow.account_id),
            expires_at: Set(flow.expires_at),
        };
        flow.insert(&self.0).await.map(|_| ()).map_err(failed)
    }

    /// Retire et rend une connexion commencée. Elle ne peut servir qu'une fois.
    pub(crate) async fn take_flow(&self, digest: &str, now: i64) -> Result<Option<flow::Model>> {
        let query = flow::Entity::find_by_id(digest).filter(flow::Column::ExpiresAt.gt(now));
        let found = query.one(&self.0).await.map_err(failed)?;
        let deleted = flow::Entity::delete_by_id(digest).exec(&self.0).await;
        let is_first = deleted.map_err(failed)?.rows_affected == 1;
        Ok(found.filter(|_| is_first))
    }

    pub(crate) async fn external_account(
        &self,
        provider: &str,
        subject: &str,
    ) -> Result<Option<i64>> {
        let key = (provider.to_owned(), token::digest(subject));
        let found = identity::Entity::find_by_id(key).one(&self.0).await;
        Ok(found.map_err(failed)?.map(|identity| identity.account_id))
    }

    pub(crate) async fn link(&self, provider: &str, subject: &str, account_id: i64) -> Result<()> {
        let identity = row(provider, subject, account_id);
        identity.insert(&self.0).await.map(|_| ()).map_err(failed)
    }

    pub(crate) async fn linked_providers(&self, account_id: i64) -> Result<Vec<String>> {
        let query = identity::Entity::find()
            .filter(identity::Column::AccountId.eq(account_id))
            .order_by_asc(identity::Column::Provider);
        let rows = query.all(&self.0).await.map_err(failed)?;
        let mut names: Vec<_> = rows.into_iter().map(|row| row.provider).collect();
        names.dedup();
        Ok(names)
    }

    /// Retire un fournisseur et les liaisons commencées. Rend `false` si rien n'était relié.
    pub(crate) async fn unlink(&self, provider: &str, account_id: i64) -> Result<bool> {
        let transaction = self.0.begin().await.map_err(failed)?;
        forget_flows(&transaction, account_id).await?;
        let links = identity::Entity::delete_many()
            .filter(identity::Column::AccountId.eq(account_id))
            .filter(identity::Column::Provider.eq(provider));
        let removed = links.exec(&transaction).await.map_err(failed)?;
        transaction.commit().await.map_err(failed)?;
        Ok(removed.rows_affected > 0)
    }

    /// Crée un compte et son lien ensemble.
    pub(crate) async fn create_external(
        &self,
        provider: &str,
        subject: &str,
        email: &str,
        password_hash: String,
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
        let identity = row(provider, subject, account.id);
        identity.insert(&transaction).await.map_err(failed)?;
        transaction.commit().await.map_err(failed)?;
        Ok(account)
    }
}
