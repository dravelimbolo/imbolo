//! Départ des travaux planifiés.

use imbolo_runtime::job::Schedule;
use imbolo_runtime::time::Instant;
use sea_orm::entity::prelude::*;
use sea_orm::sea_query::Expr;
use sea_orm::{ActiveValue::Set, SqlErr, TransactionTrait};

use super::tables::schedule::{ActiveModel, Column, Entity, Model};
use super::tables::task;
use super::{milliseconds, row};

/// Travail qui recommence à des moments prévus.
pub(super) struct Planned {
    pub schedule: Schedule,
    pub payload: String,
}

impl Planned {
    /// Enregistre une planification nouvelle ou modifiée.
    pub(super) async fn save(
        &self,
        name: &str,
        moment: Instant,
        database: &DatabaseConnection,
    ) -> Result<(), DbErr> {
        let rule = self.schedule.to_string();
        let next_run = milliseconds(self.schedule.next_after(moment));
        let Some(known) = Entity::find_by_id(name.to_owned()).one(database).await? else {
            let row = ActiveModel {
                name: Set(name.to_owned()),
                rule: Set(rule),
                next_run: Set(next_run),
            };
            let saved = Entity::insert(row).exec_without_returning(database).await;
            return match saved {
                // Un autre processus vient de l'enregistrer.
                Err(error) if is_known(&error) => Ok(()),
                saved => saved.map(drop),
            };
        };
        if known.rule != rule {
            Entity::update_many()
                .col_expr(Column::Rule, Expr::value(rule))
                .col_expr(Column::NextRun, Expr::value(next_run))
                .filter(Column::Name.eq(name))
                .filter(Column::Rule.eq(known.rule))
                .exec(database)
                .await?;
        }
        Ok(())
    }

    /// Fait partir le travail si son moment est venu.
    ///
    /// Après un arrêt, plusieurs moments passés comptent pour un seul départ.
    pub(super) async fn start(
        &self,
        name: &str,
        now: i64,
        database: &DatabaseConnection,
    ) -> Result<(), DbErr> {
        let due = Entity::find_by_id(name.to_owned())
            .filter(Column::NextRun.lte(now))
            .one(database)
            .await?;
        match due {
            Some(due) => self.advance(due, now, database).await,
            None => Ok(()),
        }
    }

    /// Avance la planification et confie le travail, dans une seule transaction.
    async fn advance(
        &self,
        due: Model,
        now: i64,
        database: &DatabaseConnection,
    ) -> Result<(), DbErr> {
        let moment = Instant::from_seconds(now / 1_000).map_err(|e| DbErr::Custom(e.message))?;
        let transaction = database.begin().await?;
        let next_run = milliseconds(self.schedule.next_after(moment));
        let updated = Entity::update_many()
            .col_expr(Column::NextRun, Expr::value(next_run))
            .filter(Column::Name.eq(&due.name))
            .filter(Column::NextRun.eq(due.next_run))
            .exec(&transaction)
            .await?;
        if updated.rows_affected == 0 {
            // Un autre processus l'a fait partir.
            return transaction.rollback().await;
        }
        let previous = task::Entity::find()
            .filter(task::Column::Name.eq(&due.name))
            .filter(task::Column::Planned.eq(true))
            .filter(task::Column::Failed.eq(false))
            .count(&transaction)
            .await?;
        if previous == 0 {
            let row = row(&due.name, self.payload.clone(), due.next_run, true);
            task::Entity::insert(row)
                .exec_without_returning(&transaction)
                .await?;
        } else {
            tracing::warn!(
                "tâche {} : départ annulé, le précédent n'est pas terminé",
                due.name
            );
        }
        transaction.commit().await
    }
}

fn is_known(error: &DbErr) -> bool {
    matches!(error.sql_err(), Some(SqlErr::UniqueConstraintViolation(_)))
}
