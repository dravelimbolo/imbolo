//! Tables des tâches.

pub(super) mod task {
    use sea_orm::entity::prelude::*;

    /// Travail en attente ou en cours. Il disparaît une fois fait.
    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
    #[sea_orm(table_name = "fw_tasks")]
    pub struct Model {
        #[sea_orm(primary_key)]
        pub id: i64,
        pub name: String,
        #[sea_orm(column_type = "Text")]
        pub payload: String,
        /// Vrai pour un travail venu d'une planification.
        pub planned: bool,
        /// Essais commencés. Ce nombre désigne aussi le processus qui a la réservation.
        pub attempts: i32,
        /// Échecs autres que des pannes, seuls comptés pour mettre de côté.
        pub refusals: i32,
        pub next_attempt: i64,
        pub failed: bool,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

pub(super) mod schedule {
    use sea_orm::entity::prelude::*;

    /// Prochain départ d'un travail planifié.
    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
    #[sea_orm(table_name = "fw_schedules")]
    pub struct Model {
        #[sea_orm(primary_key, auto_increment = false)]
        pub name: String,
        pub rule: String,
        pub next_run: i64,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}
