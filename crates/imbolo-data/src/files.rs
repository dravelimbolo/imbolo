//! Fichiers joints aux éléments d'une ressource, dans une table à part.
//!
//! La base supprime le fichier avec son élément, et une liste ne lit jamais les contenus.

use std::collections::HashMap;

use async_trait::async_trait;
use imbolo_runtime::Result;
use imbolo_runtime::file::{File, FileInfo, FileStore};
use sea_orm::sea_query::{
    Alias, ColumnDef, Expr, ExprTrait, ForeignKey, ForeignKeyAction, OnConflict, Query, Table,
};
use sea_orm::{ConnectionTrait, DatabaseConnection, DbBackend, DbErr, QueryResult, SqlErr};
use sea_orm_migration::prelude::SchemaManager;

use crate::error;

const ITEM: &str = "item_id";
const NAME: &str = "name";
const MEDIA_TYPE: &str = "media_type";
const SIZE: &str = "size";
const CONTENT: &str = "content";

/// Fichiers d'une table créée par [`create_table`].
#[derive(Debug, Clone)]
pub struct Files {
    database: DatabaseConnection,
    table: &'static str,
}

impl Files {
    /// Ouvre les fichiers de cette table.
    #[must_use]
    pub const fn new(database: DatabaseConnection, table: &'static str) -> Self {
        Self { database, table }
    }

    async fn fetch(&self, items: Vec<i64>, columns: &[&str]) -> Result<Vec<QueryResult>> {
        let mut query = Query::select();
        query
            .columns(columns.iter().map(|name| Alias::new(*name)))
            .from(Alias::new(self.table))
            .and_where(Expr::col(Alias::new(ITEM)).is_in(items));
        let rows = self.database.query_all(&query).await;
        rows.map_err(|cause| error(&cause))
    }
}

#[async_trait]
impl FileStore for Files {
    async fn describe(&self, items: Vec<i64>) -> Result<HashMap<i64, FileInfo>> {
        if items.is_empty() {
            return Ok(HashMap::new());
        }
        let columns = [ITEM, NAME, MEDIA_TYPE, SIZE];
        let rows = self.fetch(items, &columns).await?;
        let found = rows
            .iter()
            .map(|row| Ok((row.try_get("", ITEM)?, info(row)?)));
        let found = found.collect::<std::result::Result<_, DbErr>>();
        found.map_err(|cause| error(&cause))
    }

    async fn read(&self, item: i64) -> Result<Option<File>> {
        let columns = [NAME, MEDIA_TYPE, SIZE, CONTENT];
        let rows = self.fetch(vec![item], &columns).await?;
        let file = rows.first().map(|row| {
            Ok(File {
                info: info(row)?,
                content: row.try_get("", CONTENT)?,
            })
        });
        file.transpose().map_err(|cause: DbErr| error(&cause))
    }

    async fn write(&self, item: i64, file: File) -> Result<bool> {
        let columns = [ITEM, NAME, MEDIA_TYPE, SIZE, CONTENT].map(Alias::new);
        let File { info, content } = file;
        let mut query = Query::insert();
        query
            .into_table(Alias::new(self.table))
            .columns(columns.clone())
            .values_panic([
                item.into(),
                info.name.into(),
                info.media_type.into(),
                info.size.into(),
                content.into(),
            ])
            .on_conflict(
                OnConflict::column(Alias::new(ITEM))
                    .update_columns(columns.into_iter().skip(1))
                    .to_owned(),
            );
        match self.database.execute(&query).await {
            Ok(_) => Ok(true),
            // L'élément n'existe pas, ou vient d'être supprimé.
            Err(cause) if is_orphan(&cause) => Ok(false),
            Err(cause) => Err(error(&cause)),
        }
    }

    async fn remove(&self, item: i64) -> Result<bool> {
        let mut query = Query::delete();
        query
            .from_table(Alias::new(self.table))
            .and_where(Expr::col(Alias::new(ITEM)).eq(item));
        let removed = self.database.execute(&query).await;
        let removed = removed.map_err(|cause| error(&cause))?;
        Ok(removed.rows_affected() > 0)
    }
}

fn is_orphan(cause: &DbErr) -> bool {
    matches!(
        cause.sql_err(),
        Some(SqlErr::ForeignKeyConstraintViolation(_))
    )
}

fn info(row: &QueryResult) -> std::result::Result<FileInfo, DbErr> {
    Ok(FileInfo {
        name: row.try_get("", NAME)?,
        media_type: row.try_get("", MEDIA_TYPE)?,
        size: row.try_get("", SIZE)?,
    })
}

/// Crée la table `table` des fichiers joints aux éléments de `owner`.
///
/// # Errors
///
/// Renvoie l'erreur de la base.
pub async fn create_table(
    manager: &SchemaManager<'_>,
    table: &str,
    owner: &str,
) -> std::result::Result<(), DbErr> {
    let mut content = ColumnDef::new(Alias::new(CONTENT));
    if manager.get_database_backend() == DbBackend::MySql {
        // `BLOB` s'arrête à 64 Kio.
        content.custom(Alias::new("LONGBLOB"));
    } else {
        content.blob();
    }
    let mut key = ForeignKey::create();
    key.from(Alias::new(table), Alias::new(ITEM))
        .to(Alias::new(owner), Alias::new("id"))
        .on_delete(ForeignKeyAction::Cascade);
    let mut definition = Table::create();
    definition
        .table(Alias::new(table))
        .col(
            ColumnDef::new(Alias::new(ITEM))
                .big_integer()
                .not_null()
                .primary_key(),
        )
        .col(ColumnDef::new(Alias::new(NAME)).string_len(255).not_null())
        .col(
            ColumnDef::new(Alias::new(MEDIA_TYPE))
                .string_len(100)
                .not_null(),
        )
        .col(ColumnDef::new(Alias::new(SIZE)).big_integer().not_null())
        .col(content.not_null())
        .foreign_key(&mut key);
    manager.create_table(definition).await
}

/// Supprime une table de fichiers.
///
/// # Errors
///
/// Renvoie l'erreur de la base.
pub async fn drop_table(
    manager: &SchemaManager<'_>,
    table: &str,
) -> std::result::Result<(), DbErr> {
    let mut definition = Table::drop();
    manager
        .drop_table(definition.table(Alias::new(table)).to_owned())
        .await
}
