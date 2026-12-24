//! Table des sessions ouvertes.

use imbolo_data::sea_orm::{self, entity::prelude::*};

#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
#[sea_orm(table_name = "auth_sessions")]
pub struct Model {
    /// Empreinte du jeton, jamais le jeton.
    #[sea_orm(primary_key, auto_increment = false)]
    pub digest: String,
    pub account_id: i64,
    pub expires_at: i64,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
