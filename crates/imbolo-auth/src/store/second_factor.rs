//! Tables de la double authentification.

use imbolo_data::sea_orm::ActiveValue::Set;
use imbolo_data::sea_orm::sea_query::Expr;
use imbolo_data::sea_orm::{
    ActiveModelTrait, ColumnTrait, EntityTrait, QueryFilter, TransactionTrait,
};
use imbolo_runtime::Result;

use super::{Store, failed, session};

pub(crate) mod factor {
    use imbolo_data::sea_orm::{self, entity::prelude::*};

    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
    #[sea_orm(table_name = "auth_second_factors")]
    pub struct Model {
        #[sea_orm(primary_key, auto_increment = false)]
        pub account_id: i64,
        /// Secret partagé avec le téléphone, en base 32.
        pub secret: String,
        /// Faux tant qu'aucun code n'a été vérifié.
        pub active: bool,
        /// Dernier intervalle de 30 secondes dont le code a servi.
        pub last_step: i64,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

mod recovery {
    use imbolo_data::sea_orm::{self, entity::prelude::*};

    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
    #[sea_orm(table_name = "auth_recovery_codes")]
    pub struct Model {
        #[sea_orm(primary_key, auto_increment = false)]
        pub account_id: i64,
        #[sea_orm(primary_key, auto_increment = false)]
        pub digest: String,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

impl Store {
    pub(crate) async fn second_factor(&self, account_id: i64) -> Result<Option<factor::Model>> {
        let query = factor::Entity::find_by_id(account_id);
        query.one(&self.0).await.map_err(failed)
    }

    /// Remplace un secret jamais activé. Un secret actif n'est pas modifié.
    pub(crate) async fn prepare_second_factor(
        &self,
        account_id: i64,
        secret: String,
    ) -> Result<()> {
        let transaction = self.0.begin().await.map_err(failed)?;
        let unused = factor::Entity::delete_many()
            .filter(factor::Column::AccountId.eq(account_id))
            .filter(factor::Column::Active.eq(false));
        unused.exec(&transaction).await.map_err(failed)?;
        let factor = factor::ActiveModel {
            account_id: Set(account_id),
            secret: Set(secret),
            active: Set(false),
            last_step: Set(0),
        };
        factor.insert(&transaction).await.map_err(failed)?;
        transaction.commit().await.map_err(failed)
    }

    /// Active le secret, enregistre les codes de secours et ferme les autres sessions ensemble.
    ///
    /// Une session volée avant la protection ne lui survit donc pas.
    pub(crate) async fn activate_second_factor(
        &self,
        account_id: i64,
        digests: Vec<String>,
        kept_session: &str,
    ) -> Result<()> {
        let transaction = self.0.begin().await.map_err(failed)?;
        let activation = factor::Entity::update_many()
            .col_expr(factor::Column::Active, Expr::value(true))
            .filter(factor::Column::AccountId.eq(account_id));
        activation.exec(&transaction).await.map_err(failed)?;
        for digest in digests {
            let code = recovery::ActiveModel {
                account_id: Set(account_id),
                digest: Set(digest),
            };
            code.insert(&transaction).await.map_err(failed)?;
        }
        let others = session::Entity::delete_many()
            .filter(session::Column::AccountId.eq(account_id))
            .filter(session::Column::Digest.ne(kept_session));
        others.exec(&transaction).await.map_err(failed)?;
        transaction.commit().await.map_err(failed)
    }

    pub(crate) async fn remove_second_factor(&self, account_id: i64) -> Result<()> {
        let transaction = self.0.begin().await.map_err(failed)?;
        let codes =
            recovery::Entity::delete_many().filter(recovery::Column::AccountId.eq(account_id));
        codes.exec(&transaction).await.map_err(failed)?;
        let factor = factor::Entity::delete_by_id(account_id);
        factor.exec(&transaction).await.map_err(failed)?;
        transaction.commit().await.map_err(failed)
    }

    /// Consomme un intervalle. Rend `false` si lui ou un suivant a déjà servi.
    ///
    /// La base tranche en une seule requête : deux connexions simultanées ne
    /// peuvent pas employer le même code.
    pub(crate) async fn use_step(&self, account_id: i64, step: i64) -> Result<bool> {
        let update = factor::Entity::update_many()
            .col_expr(factor::Column::LastStep, Expr::value(step))
            .filter(factor::Column::AccountId.eq(account_id))
            .filter(factor::Column::LastStep.lt(step));
        let result = update.exec(&self.0).await.map_err(failed)?;
        Ok(result.rows_affected == 1)
    }

    /// Consomme un code de secours. Rend `false` s'il est inconnu ou déjà utilisé.
    pub(crate) async fn use_recovery_code(&self, account_id: i64, digest: &str) -> Result<bool> {
        let code = recovery::Entity::delete_by_id((account_id, digest.to_owned()));
        let result = code.exec(&self.0).await.map_err(failed)?;
        Ok(result.rows_affected == 1)
    }
}
