//! Colonnes propres à Imbolo, faites sur un type que SeaORM connaît déjà.

/// Relie une colonne au type que SeaORM connaît déjà.
macro_rules! column {
    ($column:ty, $value:ty, $stored:ident $(, $scale:ident)?) => {
        impl$(<const $scale: u32>)? From<$value> for $column {
            fn from(value: $value) -> Self {
                Self(value)
            }
        }

        impl$(<const $scale: u32>)? From<$column> for $value {
            fn from(column: $column) -> Self {
                column.0
            }
        }

        impl$(<const $scale: u32>)? From<$column> for sea_orm::Value {
            fn from(column: $column) -> Self {
                $stored::from(column).into()
            }
        }

        impl$(<const $scale: u32>)? sea_orm::TryGetable for $column {
            fn try_get_by<I: sea_orm::ColIdx>(row: &sea_orm::QueryResult, index: I) -> Result<Self, sea_orm::TryGetError> {
                let stored = <$stored as sea_orm::TryGetable>::try_get_by(row, index)?;
                stored.try_into().map_err(|_| {
                    sea_orm::DbErr::Type(format!("valeur enregistrée illisible : {stored}")).into()
                })
            }
        }

        impl$(<const $scale: u32>)? sea_orm::sea_query::ValueType for $column {
            fn try_from(value: sea_orm::Value) -> Result<Self, sea_orm::sea_query::ValueTypeErr> {
                let stored = <$stored as sea_orm::sea_query::ValueType>::try_from(value)?;
                stored.try_into().map_err(|_| sea_orm::sea_query::ValueTypeErr)
            }

            fn type_name() -> String {
                stringify!($column).to_owned()
            }

            fn array_type() -> sea_orm::sea_query::ArrayType {
                <$stored as sea_orm::sea_query::ValueType>::array_type()
            }

            fn column_type() -> sea_orm::sea_query::ColumnType {
                <$stored as sea_orm::sea_query::ValueType>::column_type()
            }
        }

        impl$(<const $scale: u32>)? sea_orm::sea_query::Nullable for $column {
            fn null() -> sea_orm::Value {
                <$stored as sea_orm::sea_query::Nullable>::null()
            }
        }
    };
}

pub(crate) use column;
