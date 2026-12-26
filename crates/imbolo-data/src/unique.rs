//! Valeurs qui ne peuvent exister qu'une fois dans une table.
//!
//! La base décide seule : vérifier avant d'écrire laisserait passer deux demandes simultanées.

use imbolo_runtime::Error;
use sea_orm::{DbErr, SqlErr};

use crate::migration::prelude::*;

/// PostgreSQL limite le nom d'un index à 63 caractères.
const MAXIMUM_INDEX_NAME: usize = 60;

fn index_name(table: &str, column: &str) -> String {
    let name = format!("unique_{table}_{column}");
    name[name.len().saturating_sub(MAXIMUM_INDEX_NAME)..].to_owned()
}

/// Interdit deux lignes avec la même valeur. À appeler dans la migration qui crée la colonne.
///
/// # Errors
///
/// Renvoie une erreur si la base refuse la création, par exemple parce qu'une valeur est déjà répétée.
pub async fn create_index(
    manager: &SchemaManager<'_>,
    table: &str,
    column: &str,
) -> Result<(), DbErr> {
    let mut index = Index::create();
    index
        .name(index_name(table, column))
        .table(Alias::new(table))
        .col(Alias::new(column))
        .unique();
    manager.create_index(index).await
}

/// Comme [`crate::error`], en nommant le champ dont la valeur est déjà prise.
#[must_use]
pub fn error(cause: &DbErr, table: &str, columns: &[&str]) -> Error {
    let mut error = crate::error(cause);
    if let Some(SqlErr::UniqueConstraintViolation(message)) = cause.sql_err() {
        let column = columns.iter().find(|column| names(&message, table, column));
        error.fields = column
            .map(|column| ((*column).to_owned(), error.message.clone()))
            .into_iter()
            .collect();
    }
    error
}

/// SQLite nomme la colonne, `PostgreSQL` et `MySQL` nomment l'index. Le nom est toujours à la fin :
/// une valeur recopiée dans le message ne peut pas désigner un autre champ.
fn names(message: &str, table: &str, column: &str) -> bool {
    let message = message.trim_end_matches(['"', '\'', '`']);
    let last = message.rsplit([' ', '"', '\'', '`']).next();
    let last = last.unwrap_or_default();
    let index = index_name(table, column);
    last == format!("{table}.{column}") || last.rsplit('.').next() == Some(index.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retrouve_la_colonne_dans_le_message_de_chaque_base() {
        for message in [
            "UNIQUE constraint failed: annuaire_membres.courriel",
            "duplicate key value violates unique constraint \"unique_annuaire_membres_courriel\"",
            "Duplicate entry 'a' for key 'annuaire_membres.unique_annuaire_membres_courriel'",
        ] {
            assert!(names(message, "annuaire_membres", "courriel"), "{message}");
            assert!(!names(message, "annuaire_membres", "nom"), "{message}");
        }
        let trap = "Duplicate entry 'unique_annuaire_membres_nom' for key 'annuaire_membres.unique_annuaire_membres_courriel'";
        assert!(!names(trap, "annuaire_membres", "nom"));
    }
}
