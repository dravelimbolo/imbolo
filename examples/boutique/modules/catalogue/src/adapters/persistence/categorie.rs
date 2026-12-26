//! Stockage de Categorie et ses migrations.

use std::sync::Arc;

use async_trait::async_trait;
use imbolo_data::migration::{Migrations, prelude::*, schema};
use imbolo_data::sea_orm::{
    self, ActiveValue::Set, DatabaseConnection, PaginatorTrait, QuerySelect, entity::prelude::*,
};

use crate::application::categorie::CategorieRepository;
use crate::domain::categorie::{Categorie, CategorieContent, CategorieSearch, CategorieSort};

const TABLE: &str = "catalogue_categories";

#[derive(Clone, Debug, PartialEq, DeriveEntityModel)]
#[sea_orm(table_name = "catalogue_categories")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i64,
    pub nom: String,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}

impl From<Model> for Categorie {
    fn from(row: Model) -> Self {
        Self {
            id: row.id,
            content: CategorieContent { nom: row.nom },
        }
    }
}

fn row(content: CategorieContent) -> ActiveModel {
    ActiveModel {
        nom: Set(content.nom),
        ..Default::default()
    }
}

/// Nomme le champ dont la valeur est déjà prise.
fn refused(cause: &DbErr) -> imbolo_runtime::Error {
    imbolo_data::unique::error(cause, TABLE, &["nom"])
}

/// Éléments qui répondent aux critères.
fn matching(search: &CategorieSearch) -> sea_orm::Select<Entity> {
    imbolo_data::search::containing(Entity::find(), &search.search, [Column::Nom])
}

/// Colonne de la table pour chaque ordre possible.
fn column(sort: CategorieSort) -> Column {
    match sort {
        CategorieSort::Id => Column::Id,
        CategorieSort::Nom => Column::Nom,
    }
}

/// Ouvre le stockage sur la base du module.
pub fn repository(database: DatabaseConnection) -> Arc<dyn CategorieRepository> {
    Arc::new(DatabaseCategorieRepository { database })
}

struct DatabaseCategorieRepository {
    database: DatabaseConnection,
}

#[async_trait]
impl CategorieRepository for DatabaseCategorieRepository {
    async fn list(
        &self,
        search: &CategorieSearch,
        page: u64,
        size: u64,
    ) -> imbolo_runtime::Result<Vec<Categorie>> {
        let order = search
            .sort
            .map(|order| (column(order.column), order.is_descending));
        let query = imbolo_data::search::sorted(matching(search), order, Column::Id);
        let query = query.offset(page * size).limit(size);
        let rows = query
            .all(&self.database)
            .await
            .map_err(|e| imbolo_data::error(&e))?;
        Ok(rows.into_iter().map(Into::into).collect())
    }

    async fn count(&self, search: &CategorieSearch) -> imbolo_runtime::Result<u64> {
        let total = matching(search).count(&self.database).await;
        total.map_err(|e| imbolo_data::error(&e))
    }

    async fn find(&self, id: i64) -> imbolo_runtime::Result<Option<Categorie>> {
        let found = Entity::find_by_id(id).one(&self.database).await;
        Ok(found.map_err(|e| imbolo_data::error(&e))?.map(Into::into))
    }

    async fn insert(&self, content: CategorieContent) -> imbolo_runtime::Result<Categorie> {
        let saved = row(content).insert(&self.database).await;
        saved.map(Into::into).map_err(|e| refused(&e))
    }

    async fn update(
        &self,
        id: i64,
        content: CategorieContent,
    ) -> imbolo_runtime::Result<Option<Categorie>> {
        let mut row = row(content);
        row.id = Set(id);
        match row.update(&self.database).await {
            Ok(saved) => Ok(Some(saved.into())),
            Err(DbErr::RecordNotUpdated | DbErr::RecordNotFound(_)) => Ok(None),
            Err(error) => Err(refused(&error)),
        }
    }

    async fn delete(&self, id: i64) -> imbolo_runtime::Result<bool> {
        let deleted = Entity::delete_by_id(id).exec(&self.database).await;
        Ok(deleted.map_err(|e| imbolo_data::error(&e))?.rows_affected > 0)
    }
}

/// Migrations de la table. Ajouter les suivantes à la fin, sans modifier celles déjà livrées.
pub fn migrations() -> Migrations {
    vec![Box::new(CreateTable)]
}

struct CreateTable;

impl MigrationName for CreateTable {
    fn name(&self) -> &'static str {
        "m20261226_013255_creer_categories"
    }
}

#[async_trait]
impl MigrationTrait for CreateTable {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let mut table = Table::create();
        table
            .table(Alias::new(TABLE))
            .col(schema::big_pk_auto("id"))
            .col(schema::string("nom"));
        manager.create_table(table).await?;
        imbolo_data::unique::create_index(manager, TABLE, "nom").await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let mut table = Table::drop();
        manager
            .drop_table(table.table(Alias::new(TABLE)).to_owned())
            .await
    }
}
