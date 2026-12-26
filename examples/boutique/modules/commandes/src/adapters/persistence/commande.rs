//! Stockage de Commande et ses migrations.

use std::sync::Arc;

use async_trait::async_trait;
use imbolo_data::migration::{Migrations, prelude::*, schema};
use imbolo_data::sea_orm::{
    self, ActiveValue::Set, DatabaseConnection, PaginatorTrait, QuerySelect, entity::prelude::*,
};

use crate::application::commande::CommandeRepository;
use crate::domain::commande::{Commande, CommandeContent, CommandeSearch, CommandeSort};

const TABLE: &str = "commandes_commandes";

#[derive(Clone, Debug, PartialEq, DeriveEntityModel)]
#[sea_orm(table_name = "commandes_commandes")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i64,
    pub reference: String,
    pub produit: i64,
    pub article: String,
    pub quantite: i64,
    pub total: imbolo_data::decimal::DecimalColumn<2>,
    pub passee_le: imbolo_data::time::InstantColumn,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}

impl From<Model> for Commande {
    fn from(row: Model) -> Self {
        Self {
            id: row.id,
            content: CommandeContent {
                reference: row.reference,
                produit: row.produit,
                article: row.article,
                quantite: row.quantite,
                total: row.total.into(),
                passee_le: row.passee_le.into(),
            },
        }
    }
}

fn row(content: CommandeContent) -> ActiveModel {
    ActiveModel {
        reference: Set(content.reference),
        produit: Set(content.produit),
        article: Set(content.article),
        quantite: Set(content.quantite),
        total: Set(content.total.into()),
        passee_le: Set(content.passee_le.into()),
        ..Default::default()
    }
}

/// Nomme le champ dont la valeur est déjà prise.
fn refused(cause: &DbErr) -> imbolo_runtime::Error {
    imbolo_data::unique::error(cause, TABLE, &["reference"])
}

/// Éléments qui répondent aux critères.
fn matching(search: &CommandeSearch) -> sea_orm::Select<Entity> {
    imbolo_data::search::containing(
        Entity::find(),
        &search.search,
        [Column::Reference, Column::Article],
    )
}

/// Colonne de la table pour chaque ordre possible.
fn column(sort: CommandeSort) -> Column {
    match sort {
        CommandeSort::Id => Column::Id,
        CommandeSort::Reference => Column::Reference,
        CommandeSort::Produit => Column::Produit,
        CommandeSort::Article => Column::Article,
        CommandeSort::Quantite => Column::Quantite,
        CommandeSort::Total => Column::Total,
        CommandeSort::PasseeLe => Column::PasseeLe,
    }
}

/// Ouvre le stockage sur la base du module.
pub fn repository(database: DatabaseConnection) -> Arc<dyn CommandeRepository> {
    Arc::new(DatabaseCommandeRepository { database })
}

struct DatabaseCommandeRepository {
    database: DatabaseConnection,
}

#[async_trait]
impl CommandeRepository for DatabaseCommandeRepository {
    async fn list(
        &self,
        search: &CommandeSearch,
        page: u64,
        size: u64,
    ) -> imbolo_runtime::Result<Vec<Commande>> {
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

    async fn count(&self, search: &CommandeSearch) -> imbolo_runtime::Result<u64> {
        let total = matching(search).count(&self.database).await;
        total.map_err(|e| imbolo_data::error(&e))
    }

    async fn find(&self, id: i64) -> imbolo_runtime::Result<Option<Commande>> {
        let found = Entity::find_by_id(id).one(&self.database).await;
        Ok(found.map_err(|e| imbolo_data::error(&e))?.map(Into::into))
    }

    async fn find_by_reference(&self, reference: &str) -> imbolo_runtime::Result<Option<Commande>> {
        let found = Entity::find().filter(Column::Reference.eq(reference));
        let found = found.one(&self.database).await;
        Ok(found.map_err(|e| imbolo_data::error(&e))?.map(Into::into))
    }

    async fn insert(&self, content: CommandeContent) -> imbolo_runtime::Result<Commande> {
        let saved = row(content).insert(&self.database).await;
        saved.map(Into::into).map_err(|e| refused(&e))
    }
}

/// Migrations de la table. Ajouter les suivantes à la fin, sans modifier celles déjà livrées.
pub fn migrations() -> Migrations {
    vec![Box::new(CreateTable)]
}

struct CreateTable;

impl MigrationName for CreateTable {
    fn name(&self) -> &'static str {
        "m20261226_013256_creer_commandes"
    }
}

#[async_trait]
impl MigrationTrait for CreateTable {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let mut table = Table::create();
        table
            .table(Alias::new(TABLE))
            .col(schema::big_pk_auto("id"))
            .col(schema::string("reference"))
            .col(schema::big_integer("produit"))
            .col(schema::string("article"))
            .col(schema::big_integer("quantite"))
            .col(schema::big_integer("total"))
            .col(schema::date_time("passee_le"));
        manager.create_table(table).await?;
        imbolo_data::unique::create_index(manager, TABLE, "reference").await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let mut table = Table::drop();
        manager
            .drop_table(table.table(Alias::new(TABLE)).to_owned())
            .await
    }
}
