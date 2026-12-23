//! Tables des événements.

pub(super) mod outbox {
    use sea_orm::entity::prelude::*;

    /// Livraison en attente : une ligne par événement et par abonné.
    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
    #[sea_orm(table_name = "fw_outbox")]
    pub struct Model {
        #[sea_orm(primary_key)]
        pub id: i64,
        pub module: String,
        pub subscriber: String,
        pub event_id: String,
        pub name: String,
        #[sea_orm(column_type = "Text")]
        pub payload: String,
        /// Essais, pannes comprises : fixe l'attente et la réservation.
        pub attempts: i32,
        /// Réponses négatives de l'abonné, seules comptées pour mettre de côté.
        pub refusals: i32,
        pub next_attempt: i64,
        pub failed: bool,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

pub(super) mod inbox {
    use sea_orm::entity::prelude::*;

    /// Reçu d'un événement déjà traité.
    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
    #[sea_orm(table_name = "fw_inbox")]
    pub struct Model {
        #[sea_orm(primary_key, auto_increment = false)]
        pub subscriber: String,
        #[sea_orm(primary_key, auto_increment = false)]
        pub event_id: String,
        pub received_at: i64,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}
