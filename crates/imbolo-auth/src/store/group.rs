//! Tables des groupes et des droits.
//!
//! Un groupe porte le nom d'un rôle : `auth_roles` garde donc aussi ses membres.

use std::collections::BTreeMap;

use imbolo_data::sea_orm::ActiveValue::Set;
use imbolo_data::sea_orm::{
    ColumnTrait, DatabaseTransaction, EntityTrait, QueryFilter, QueryOrder, QuerySelect,
    TransactionTrait,
};
use imbolo_runtime::Result;
use imbolo_runtime::access::{ADMINISTRATOR, Identity};

use super::{Store, failed, role};

mod named {
    use imbolo_data::sea_orm::{self, entity::prelude::*};

    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
    #[sea_orm(table_name = "auth_groups")]
    pub struct Model {
        #[sea_orm(primary_key, auto_increment = false)]
        pub name: String,
        pub created_at: i64,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

mod of_group {
    use imbolo_data::sea_orm::{self, entity::prelude::*};

    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
    #[sea_orm(table_name = "auth_group_permissions")]
    pub struct Model {
        #[sea_orm(primary_key, auto_increment = false)]
        pub group_name: String,
        #[sea_orm(primary_key, auto_increment = false)]
        pub permission: String,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

mod of_account {
    use imbolo_data::sea_orm::{self, entity::prelude::*};

    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
    #[sea_orm(table_name = "auth_account_permissions")]
    pub struct Model {
        #[sea_orm(primary_key, auto_increment = false)]
        pub account_id: i64,
        #[sea_orm(primary_key, auto_increment = false)]
        pub permission: String,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

/// Droits de chaque groupe.
type Groups = BTreeMap<String, Vec<String>>;

impl Store {
    /// Lit les rôles et les droits de plusieurs comptes, dans l'ordre demandé.
    pub(crate) async fn identities(&self, ids: &[i64]) -> Result<Vec<Identity>> {
        let query = role::Entity::find()
            .filter(role::Column::AccountId.is_in(ids.iter().copied()))
            .order_by_asc(role::Column::Name);
        let mut roles = BTreeMap::<i64, Vec<String>>::new();
        for row in query.all(&self.0).await.map_err(failed)? {
            roles.entry(row.account_id).or_default().push(row.name);
        }
        let mut names: Vec<_> = roles.values().flatten().cloned().collect();
        names.sort_unstable();
        names.dedup();
        let groups = self.group_permissions(Some(names)).await?;
        // Un administrateur a tous les droits, sans qu'aucun soit écrit.
        let is_member = |id: &&i64| {
            let roles = roles.get(*id);
            !roles.is_some_and(|roles| roles.iter().any(|role| role == ADMINISTRATOR))
        };
        let members: Vec<_> = ids.iter().filter(is_member).copied().collect();
        let mut direct = self.direct_permissions(members).await?;
        let identities = ids.iter().map(|&id| {
            let roles = roles.remove(&id).unwrap_or_default();
            let mut permissions = direct.remove(&id).unwrap_or_default();
            if !roles.iter().any(|role| role == ADMINISTRATOR) {
                let groups = roles.iter().filter_map(|role| groups.get(role));
                permissions.extend(groups.flatten().cloned());
            }
            permissions.sort_unstable();
            permissions.dedup();
            Identity {
                id,
                roles,
                permissions,
            }
        });
        Ok(identities.collect())
    }

    /// Droits accordés directement à des comptes, sans ceux de leurs groupes.
    pub(crate) async fn direct_permissions(
        &self,
        ids: Vec<i64>,
    ) -> Result<BTreeMap<i64, Vec<String>>> {
        let mut permissions = BTreeMap::<i64, Vec<String>>::new();
        if ids.is_empty() {
            return Ok(permissions);
        }
        let query = of_account::Entity::find()
            .filter(of_account::Column::AccountId.is_in(ids))
            .order_by_asc(of_account::Column::Permission);
        for row in query.all(&self.0).await.map_err(failed)? {
            let list = permissions.entry(row.account_id).or_default();
            list.push(row.permission);
        }
        Ok(permissions)
    }

    /// Droits des groupes nommés, ou de tous.
    async fn group_permissions(&self, names: Option<Vec<String>>) -> Result<Groups> {
        let mut groups = Groups::new();
        let mut query = of_group::Entity::find().order_by_asc(of_group::Column::Permission);
        if let Some(names) = names {
            if names.is_empty() {
                return Ok(groups);
            }
            query = query.filter(of_group::Column::GroupName.is_in(names));
        }
        for row in query.all(&self.0).await.map_err(failed)? {
            let list = groups.entry(row.group_name).or_default();
            list.push(row.permission);
        }
        Ok(groups)
    }

    /// Nom, nombre de membres et droits de chaque groupe.
    pub(crate) async fn groups(&self) -> Result<Vec<(String, i64, Vec<String>)>> {
        let query = named::Entity::find().order_by_asc(named::Column::Name);
        let names = query.all(&self.0).await.map_err(failed)?;
        let counts = role::Entity::find()
            .select_only()
            .column(role::Column::Name)
            .column_as(role::Column::AccountId.count(), "members")
            .group_by(role::Column::Name)
            .into_tuple::<(String, i64)>();
        let counts = counts.all(&self.0).await.map_err(failed)?;
        let counts: BTreeMap<_, _> = counts.into_iter().collect();
        let mut permissions = self.group_permissions(None).await?;
        let groups = names.into_iter().map(|named::Model { name, .. }| {
            let members = counts.get(&name).copied().unwrap_or_default();
            let permissions = permissions.remove(&name).unwrap_or_default();
            (name, members, permissions)
        });
        Ok(groups.collect())
    }

    pub(crate) async fn add_group(
        &self,
        name: &str,
        permissions: Vec<String>,
        now: i64,
    ) -> Result<()> {
        let transaction = self.0.begin().await.map_err(failed)?;
        let group = named::ActiveModel {
            name: Set(name.to_owned()),
            created_at: Set(now),
        };
        let added = named::Entity::insert(group).exec_without_returning(&transaction);
        added.await.map_err(failed)?;
        grant_to_group(&transaction, name, permissions).await?;
        transaction.commit().await.map_err(failed)
    }

    /// Remplace les droits d'un groupe. Rend `false` s'il n'existe pas.
    pub(crate) async fn replace_group_permissions(
        &self,
        name: &str,
        permissions: Vec<String>,
    ) -> Result<bool> {
        let transaction = self.0.begin().await.map_err(failed)?;
        let found = named::Entity::find_by_id(name).one(&transaction).await;
        if found.map_err(failed)?.is_none() {
            return Ok(false);
        }
        let previous = of_group::Entity::delete_many().filter(of_group::Column::GroupName.eq(name));
        previous.exec(&transaction).await.map_err(failed)?;
        grant_to_group(&transaction, name, permissions).await?;
        transaction.commit().await.map_err(failed)?;
        Ok(true)
    }

    /// Supprime un groupe, ses droits et ses adhésions. Rend `false` s'il n'existe pas.
    ///
    /// Sans adhésion conservée, un groupe recréé avec le même nom commence sans membre.
    pub(crate) async fn delete_group(&self, name: &str) -> Result<bool> {
        let transaction = self.0.begin().await.map_err(failed)?;
        let members = role::Entity::delete_many().filter(role::Column::Name.eq(name));
        let deleted = named::Entity::delete_by_id(name).exec(&transaction).await;
        if deleted.map_err(failed)?.rows_affected == 0 {
            return Ok(false);
        }
        members.exec(&transaction).await.map_err(failed)?;
        transaction.commit().await.map_err(failed)?;
        Ok(true)
    }

    pub(crate) async fn replace_permissions(
        &self,
        account_id: i64,
        permissions: Vec<String>,
    ) -> Result<()> {
        let transaction = self.0.begin().await.map_err(failed)?;
        let previous =
            of_account::Entity::delete_many().filter(of_account::Column::AccountId.eq(account_id));
        previous.exec(&transaction).await.map_err(failed)?;
        if !permissions.is_empty() {
            let rows = permissions
                .into_iter()
                .map(|permission| of_account::ActiveModel {
                    account_id: Set(account_id),
                    permission: Set(permission),
                });
            let added = of_account::Entity::insert_many(rows);
            let added = added.exec_without_returning(&transaction).await;
            added.map_err(failed)?;
        }
        transaction.commit().await.map_err(failed)
    }
}

async fn grant_to_group(
    transaction: &DatabaseTransaction,
    name: &str,
    permissions: Vec<String>,
) -> Result<()> {
    if permissions.is_empty() {
        return Ok(());
    }
    let rows = permissions
        .into_iter()
        .map(|permission| of_group::ActiveModel {
            group_name: Set(name.to_owned()),
            permission: Set(permission),
        });
    let added = of_group::Entity::insert_many(rows);
    let added = added.exec_without_returning(transaction).await;
    added.map(|_| ()).map_err(failed)
}
