//! Réservations du stock et leur table.

use std::sync::Arc;

use async_trait::async_trait;
use catalogue_contract::Product;
use imbolo_data::migration::{Migrations, prelude::*, schema};
use imbolo_data::sea_orm::{
    self, ActiveValue::Set, DatabaseConnection, SqlErr, TransactionTrait, entity::prelude::*,
    sea_query::Expr,
};
use imbolo_runtime::{Error, ErrorKind};

use super::produit;
use crate::application::reservation::{Reservation, StockRepository};

const TABLE: &str = "catalogue_reservations";
const ON_SALE: &str = "en_vente";

#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
#[sea_orm(table_name = "catalogue_reservations")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub code: String,
    pub produit_id: i64,
    pub quantite: i64,
    pub annulee: bool,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}

/// Ouvre le stockage sur la base du module.
pub fn repository(database: DatabaseConnection) -> Arc<dyn StockRepository> {
    Arc::new(DatabaseStock { database })
}

struct DatabaseStock {
    database: DatabaseConnection,
}

#[async_trait]
impl StockRepository for DatabaseStock {
    async fn find(&self, product_id: i64) -> imbolo_runtime::Result<Option<Product>> {
        let found = produit::Entity::find_by_id(product_id)
            .one(&self.database)
            .await;
        Ok(found.map_err(|e| imbolo_data::error(&e))?.map(product))
    }

    async fn reserve(
        &self,
        key: &str,
        product_id: i64,
        quantity: i64,
    ) -> imbolo_runtime::Result<Reservation> {
        let reserved = self.try_reserve(key, product_id, quantity).await;
        match reserved {
            Ok(true) => Ok(Reservation::Reserved),
            Ok(false) => self.explain(product_id).await,
            Err(error) if is_known(&error) => self.repeated(key).await,
            Err(error) => Err(imbolo_data::error(&error)),
        }
    }

    async fn release(&self, key: &str) -> imbolo_runtime::Result<()> {
        // Une réservation peut arriver entre les deux écritures : le second essai la voit.
        for _ in 0..2 {
            match self.try_release(key).await {
                Ok(()) => return Ok(()),
                Err(error) if is_known(&error) => {
                    if self.repeated(key).await? == Reservation::Released {
                        return Ok(());
                    }
                }
                Err(error) => return Err(imbolo_data::error(&error)),
            }
        }
        let message = "l'annulation de la réservation est à reprendre";
        Err(Error::new(ErrorKind::Unavailable, message))
    }
}

impl DatabaseStock {
    /// Rend `false` si le stock ou l'état du produit ne le permet pas : rien n'est alors écrit.
    async fn try_reserve(&self, key: &str, product_id: i64, quantity: i64) -> Result<bool, DbErr> {
        let transaction = self.database.begin().await?;
        let line = line(key, product_id, quantity, false);
        Entity::insert(line)
            .exec_without_returning(&transaction)
            .await?;
        // La condition et le retrait forment une seule écriture : deux commandes simultanées ne
        // peuvent pas prendre le même objet.
        let taken = produit::Entity::update_many()
            .col_expr(
                produit::Column::Stock,
                Expr::col(produit::Column::Stock).sub(quantity),
            )
            .filter(produit::Column::Id.eq(product_id))
            .filter(produit::Column::Etat.eq(ON_SALE))
            .filter(produit::Column::Stock.gte(quantity))
            .exec(&transaction)
            .await?;
        if taken.rows_affected == 0 {
            transaction.rollback().await?;
            return Ok(false);
        }
        transaction.commit().await?;
        Ok(true)
    }

    async fn explain(&self, product_id: i64) -> imbolo_runtime::Result<Reservation> {
        Ok(match self.find(product_id).await? {
            None => Reservation::Missing,
            Some(product) if !product.is_on_sale => Reservation::Paused,
            Some(product) => Reservation::Short(product.stock),
        })
    }

    /// Réponse à une clé déjà enregistrée.
    async fn repeated(&self, key: &str) -> imbolo_runtime::Result<Reservation> {
        let found = Entity::find_by_id(key).one(&self.database).await;
        let found = found.map_err(|e| imbolo_data::error(&e))?;
        Ok(if found.is_some_and(|line| line.annulee) {
            Reservation::Released
        } else {
            Reservation::Reserved
        })
    }

    async fn try_release(&self, key: &str) -> Result<(), DbErr> {
        let transaction = self.database.begin().await?;
        let released = Entity::update_many()
            .col_expr(Column::Annulee, Expr::value(true))
            .filter(Column::Code.eq(key))
            .filter(Column::Annulee.eq(false))
            .exec(&transaction)
            .await?;
        if released.rows_affected == 0 {
            // Annulée avant d'exister : la clé est gardée pour refuser une réservation tardive.
            Entity::insert(line(key, 0, 0, true))
                .exec_without_returning(&transaction)
                .await?;
        } else if let Some(line) = Entity::find_by_id(key).one(&transaction).await? {
            produit::Entity::update_many()
                .col_expr(
                    produit::Column::Stock,
                    Expr::col(produit::Column::Stock).add(line.quantite),
                )
                .filter(produit::Column::Id.eq(line.produit_id))
                .exec(&transaction)
                .await?;
        }
        transaction.commit().await
    }
}

fn line(key: &str, product_id: i64, quantity: i64, is_released: bool) -> ActiveModel {
    ActiveModel {
        code: Set(key.to_owned()),
        produit_id: Set(product_id),
        quantite: Set(quantity),
        annulee: Set(is_released),
    }
}

fn is_known(error: &DbErr) -> bool {
    matches!(error.sql_err(), Some(SqlErr::UniqueConstraintViolation(_)))
}

fn product(row: produit::Model) -> Product {
    Product {
        id: row.id,
        name: row.nom,
        price: row.prix.into(),
        stock: row.stock,
        is_on_sale: row.etat == ON_SALE,
    }
}

/// Migrations de la table. Ajouter les suivantes à la fin, sans modifier celles déjà livrées.
pub fn migrations() -> Migrations {
    vec![Box::new(CreateTable)]
}

struct CreateTable;

impl MigrationName for CreateTable {
    fn name(&self) -> &'static str {
        "m20261226_020000_creer_reservations"
    }
}

#[async_trait]
impl MigrationTrait for CreateTable {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let mut table = Table::create();
        table
            .table(Alias::new(TABLE))
            .col(schema::string_len("code", 80).primary_key())
            .col(schema::big_integer("produit_id"))
            .col(schema::big_integer("quantite"))
            .col(schema::boolean("annulee"));
        manager.create_table(table).await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let mut table = Table::drop();
        manager
            .drop_table(table.table(Alias::new(TABLE)).to_owned())
            .await
    }
}
