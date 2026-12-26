//! Actions faites dans l'administration.

use imbolo_data::sea_orm::{
    self, ActiveValue::Set, Condition, PaginatorTrait, QueryOrder, QuerySelect, entity::prelude::*,
};
use imbolo_data::search::containing;

use super::{Store, failed};
use crate::journal::{Action, Entry, Filter};

/// Le compte n'est pas une clé étrangère : ses actions restent lisibles après sa suppression.
#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
#[sea_orm(table_name = "auth_journal")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i64,
    pub at: i64,
    pub account_id: i64,
    pub email: String,
    pub action: String,
    pub resource: String,
    pub element: String,
    pub title: String,
    /// Noms séparés par une virgule.
    pub fields: String,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}

impl Filter {
    fn condition(&self) -> Condition {
        let equal = |column: Column, value: &Option<String>| {
            value.as_ref().map(|value| column.eq(value.as_str()))
        };
        Condition::all()
            .add_option(equal(Column::Resource, &self.resource))
            .add_option(equal(Column::Element, &self.element))
            .add_option(self.action.map(|action| Column::Action.eq(action.name())))
            .add_option(self.author.map(|author| Column::AccountId.eq(author)))
    }
}

impl Store {
    /// Ajoute une action et oublie celles d'avant `limit`.
    pub(crate) async fn note(
        &self,
        entry: Entry,
        author: i64,
        limit: i64,
    ) -> imbolo_runtime::Result<()> {
        let old = Entity::delete_many().filter(Column::At.lt(limit));
        old.exec(&self.0).await.map_err(failed)?;
        let row = ActiveModel {
            at: Set(entry.at),
            account_id: Set(author),
            email: Set(entry.email),
            action: Set(entry.action.name().to_owned()),
            resource: Set(entry.resource),
            element: Set(entry.element),
            title: Set(entry.title),
            fields: Set(entry.fields.join(",")),
            ..Default::default()
        };
        row.insert(&self.0).await.map(|_| ()).map_err(failed)
    }

    /// Actions qui correspondent, la plus récente d'abord, avec leur nombre total.
    pub(crate) async fn journal(
        &self,
        filter: &Filter,
        page: u64,
        size: u64,
    ) -> imbolo_runtime::Result<(u64, Vec<Entry>)> {
        let columns = [Column::Title, Column::Email];
        let query = containing(Entity::find(), &filter.search, columns);
        let query = query.filter(filter.condition());
        let total = query.clone().count(&self.0).await.map_err(failed)?;
        let offset = page.saturating_mul(size).min(i64::MAX.unsigned_abs());
        let query = query.order_by_desc(Column::Id).offset(offset).limit(size);
        let rows = query.all(&self.0).await.map_err(failed)?;
        Ok((total, rows.into_iter().filter_map(entry).collect()))
    }
}

/// Une action inconnue vient d'une version plus récente : elle est laissée de côté.
fn entry(row: Model) -> Option<Entry> {
    let fields = row.fields.split(',').filter(|name| !name.is_empty());
    Some(Entry {
        id: row.id,
        at: row.at,
        email: row.email,
        action: Action::named(&row.action)?,
        fields: fields.map(str::to_owned).collect(),
        resource: row.resource,
        element: row.element,
        title: row.title,
    })
}
