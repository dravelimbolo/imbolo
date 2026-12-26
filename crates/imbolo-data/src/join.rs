//! Liens entre plusieurs éléments et plusieurs autres, gardés dans une table de liaison.

use std::collections::{BTreeSet, HashMap};

use imbolo_runtime::Result;
use sea_orm::sea_query::{
    Alias, ColumnDef, Expr, ExprTrait, ForeignKey, ForeignKeyAction, Index, Query, SelectStatement,
    Table,
};
use sea_orm::{
    ConnectionTrait, DatabaseConnection, DatabaseTransaction, DbErr, EntityTrait, QueryResult,
};
use sea_orm_migration::prelude::SchemaManager;

use crate::error;
use crate::links::{self, Target};

const ITEM: &str = "item_id";
const LINKED: &str = "linked_id";

/// Éléments liés à un autre, dans l'ordre de leur création.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Linked {
    /// Identifiants.
    pub ids: Vec<i64>,
    /// Noms affichés, dans le même ordre.
    pub names: Vec<String>,
}

/// Table de liaison, créée par [`Join::create`].
#[derive(Debug, Clone, Copy)]
pub struct Join {
    table: &'static str,
}

impl Join {
    /// Désigne la table qui garde les liens.
    #[must_use]
    pub const fn new(table: &'static str) -> Self {
        Self { table }
    }

    /// Crée la table entre `owner` et `target`.
    ///
    /// Supprimer un élément de `owner` retire ses liens. Un élément de `target` encore lié ne se
    /// supprime pas.
    ///
    /// # Errors
    ///
    /// Renvoie l'erreur de la base.
    pub async fn create(
        &self,
        manager: &SchemaManager<'_>,
        owner: &str,
        target: &str,
    ) -> std::result::Result<(), DbErr> {
        let mut key = ForeignKey::create();
        key.from(Alias::new(self.table), Alias::new(ITEM))
            .to(Alias::new(owner), Alias::new("id"))
            .on_delete(ForeignKeyAction::Cascade);
        let column = |name| {
            let mut column = ColumnDef::new(Alias::new(name));
            column.big_integer().not_null();
            column
        };
        let mut pair = Index::create();
        pair.col(Alias::new(ITEM)).col(Alias::new(LINKED));
        let mut table = Table::create();
        table
            .table(Alias::new(self.table))
            .col(column(ITEM))
            .col(column(LINKED))
            .primary_key(&mut pair)
            .foreign_key(&mut key)
            .foreign_key(&mut links::key(self.table, LINKED, target));
        manager.create_table(table).await?;
        links::create_index(manager, self.table, LINKED).await
    }

    /// Supprime la table.
    ///
    /// # Errors
    ///
    /// Renvoie l'erreur de la base.
    pub async fn drop(&self, manager: &SchemaManager<'_>) -> std::result::Result<(), DbErr> {
        let mut table = Table::drop();
        let table = table.table(Alias::new(self.table)).to_owned();
        manager.drop_table(table).await
    }

    /// Lit les liens d'une page entière en deux requêtes, jamais une par ligne.
    ///
    /// # Errors
    ///
    /// Renvoie une erreur si la base est injoignable.
    pub async fn read<E: EntityTrait>(
        &self,
        database: &DatabaseConnection,
        items: impl Iterator<Item = i64>,
        target: &Target<E>,
    ) -> Result<HashMap<i64, Linked>> {
        let items: BTreeSet<_> = items.collect();
        if items.is_empty() {
            return Ok(HashMap::new());
        }
        let mut query = Query::select();
        query
            .columns([ITEM, LINKED].map(Alias::new))
            .from(Alias::new(self.table))
            .and_where(Expr::col(Alias::new(ITEM)).is_in(items))
            .order_by(Alias::new(LINKED), sea_orm::Order::Asc);
        let rows = database.query_all(&query).await;
        let pairs = rows.and_then(|rows| {
            rows.iter()
                .map(pair)
                .collect::<std::result::Result<Vec<_>, _>>()
        });
        let pairs = pairs.map_err(|cause| error(&cause))?;
        let names = target.names(database, pairs.iter().map(|(_, id)| *id));
        let names = names.await?;
        let mut found: HashMap<i64, Linked> = HashMap::new();
        for (item, id) in pairs {
            // Un élément supprimé entre les deux lectures n'est plus lié.
            if let Some(name) = names.get(&id) {
                let linked = found.entry(item).or_default();
                linked.ids.push(id);
                linked.names.push(name.clone());
            }
        }
        Ok(found)
    }

    /// Remplace les liens d'un élément. Un identifiant répété compte une fois.
    ///
    /// À appeler dans la transaction qui enregistre l'élément : tout est gardé, ou rien.
    ///
    /// # Errors
    ///
    /// Renvoie une erreur si un élément lié n'existe plus, ou si la base est injoignable.
    pub async fn replace(
        &self,
        transaction: &DatabaseTransaction,
        item: i64,
        linked: &[i64],
    ) -> Result<()> {
        let wanted: BTreeSet<_> = linked.iter().copied().collect();
        let current = self.current(transaction, item).await?;
        // Effacer seulement ce qui existe : `MySQL` verrouille l'intervalle autour d'une ligne
        // absente, et deux créations simultanées se bloqueraient l'une l'autre.
        let removed: Vec<_> = current.difference(&wanted).copied().collect();
        if !removed.is_empty() {
            let mut query = Query::delete();
            query
                .from_table(Alias::new(self.table))
                .and_where(Expr::col(Alias::new(ITEM)).eq(item))
                .and_where(Expr::col(Alias::new(LINKED)).is_in(removed));
            let removed = transaction.execute(&query).await;
            removed.map_err(|cause| error(&cause))?;
        }
        let mut added = wanted.difference(&current).peekable();
        if added.peek().is_none() {
            return Ok(());
        }
        let mut query = Query::insert();
        query
            .into_table(Alias::new(self.table))
            .columns([ITEM, LINKED].map(Alias::new));
        for id in added {
            query.values_panic([item.into(), (*id).into()]);
        }
        let added = transaction.execute(&query).await;
        added.map(|_| ()).map_err(|cause| error(&cause))
    }

    /// Éléments liés en ce moment.
    async fn current(&self, transaction: &DatabaseTransaction, item: i64) -> Result<BTreeSet<i64>> {
        let mut query = Query::select();
        query
            .columns([ITEM, LINKED].map(Alias::new))
            .from(Alias::new(self.table))
            .and_where(Expr::col(Alias::new(ITEM)).eq(item));
        let rows = transaction.query_all(&query).await;
        let pairs = rows.and_then(|rows| rows.iter().map(pair).collect());
        let pairs: Vec<_> = pairs.map_err(|cause| error(&cause))?;
        Ok(pairs.into_iter().map(|(_, id)| id).collect())
    }

    /// Identifiants des éléments liés à `linked`, pour filtrer une liste.
    #[must_use]
    pub fn items(&self, linked: i64) -> SelectStatement {
        let mut query = Query::select();
        query
            .column(Alias::new(ITEM))
            .from(Alias::new(self.table))
            .and_where(Expr::col(Alias::new(LINKED)).eq(linked));
        query
    }
}

fn pair(row: &QueryResult) -> std::result::Result<(i64, i64), DbErr> {
    Ok((row.try_get("", ITEM)?, row.try_get("", LINKED)?))
}
