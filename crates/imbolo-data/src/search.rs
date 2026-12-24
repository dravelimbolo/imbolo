//! Recherche et ordre des listes, avec les mêmes règles sur chaque base.

use sea_orm::sea_query::{BinOper, Expr, ExprTrait, Func, NullOrdering, Order};
use sea_orm::{ColumnTrait, ColumnType, Condition, EntityTrait, QueryFilter, QueryOrder, Select};

/// Rend littéraux `%` et `_`. La barre oblique inverse a déjà un sens dans MySQL.
const ESCAPE: char = '!';

/// Garde les lignes dont l'une des colonnes contient ce texte, sans tenir compte des majuscules.
///
/// Un texte vide ne filtre rien. SQLite ne rapproche que les majuscules sans accent : `ÉTÉ` n'y
/// trouve pas `été`.
#[must_use]
pub fn containing<E: EntityTrait>(
    query: Select<E>,
    text: &str,
    columns: impl IntoIterator<Item = E::Column>,
) -> Select<E> {
    let text = text.trim();
    if text.is_empty() {
        return query;
    }
    let pattern = pattern(text);
    let matches = columns.into_iter().map(|column| {
        // La base change elle-même les deux côtés, selon ses propres règles.
        let wanted = Expr::expr(Func::lower(pattern.clone()));
        let wanted = wanted.binary(BinOper::Escape, Expr::Constant(ESCAPE.into()));
        lower(column).binary(BinOper::Like, wanted)
    });
    query.filter(matches.fold(Condition::any(), Condition::add))
}

fn pattern(text: &str) -> String {
    let mut pattern = String::from("%");
    for letter in text.chars() {
        if ['%', '_', ESCAPE].contains(&letter) {
            pattern.push(ESCAPE);
        }
        pattern.push(letter);
    }
    pattern.push('%');
    pattern
}

fn lower<C: ColumnTrait>(column: C) -> Expr {
    Expr::expr(Func::lower(Expr::col(column.as_column_ref())))
}

/// Trie sur une colonne, puis sur l'identifiant : aucune ligne ne change de page entre deux
/// lectures. Sans colonne, l'ordre est celui des identifiants.
///
/// Une valeur absente vient toujours en dernier. Un texte se trie sans tenir compte des
/// majuscules ; la place des accents dépend de la base.
#[must_use]
pub fn sorted<E: EntityTrait>(
    query: Select<E>,
    order: Option<(E::Column, bool)>,
    id: E::Column,
) -> Select<E> {
    let Some((column, is_descending)) = order else {
        return query.order_by_asc(id);
    };
    let direction = if is_descending {
        Order::Desc
    } else {
        Order::Asc
    };
    let is_text = matches!(
        column.def().get_column_type(),
        ColumnType::String(_) | ColumnType::Text
    );
    let value = if is_text {
        lower(column)
    } else {
        Expr::col(column.as_column_ref())
    };
    let query = query.order_by_with_nulls(value, direction, NullOrdering::Last);
    query.order_by_asc(id)
}
