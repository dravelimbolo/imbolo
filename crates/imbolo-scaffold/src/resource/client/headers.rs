//! Titres des colonnes, avec un lien qui trie la liste.

use super::super::Field;
use super::super::search::is_sortable;

/// Titre d'une colonne, avec un lien qui la trie.
pub(super) fn react(field: &Field) -> String {
    let (name, label) = (&field.name, field.label());
    if !is_sortable(field) {
        return format!("      <th scope=\"col\">{{t(\"{label}\")}}</th>\n");
    }
    format!(
        "      <th scope=\"col\" aria-sort={{criteria.direction(\"{name}\")}}><Link to={{withParameters(\"\", criteria.sorted(\"{name}\"))}}>{{t(\"{label}\")}}</Link></th>\n"
    )
}

pub(super) fn vue(field: &Field) -> String {
    let (name, label) = (&field.name, field.label());
    if !is_sortable(field) {
        return format!("        <th scope=\"col\">{{{{ t(\"{label}\") }}}}</th>\n");
    }
    format!(
        "        <th scope=\"col\" :aria-sort=\"criteria.direction('{name}')\"><RouterLink :to=\"{{ path: PATH, query: criteria.sorted('{name}') }}\">{{{{ t(\"{label}\") }}}}</RouterLink></th>\n"
    )
}

pub(super) fn angular(field: &Field) -> String {
    let (name, label) = (&field.name, field.label());
    if !is_sortable(field) {
        return format!("        <th scope=\"col\">{{{{ t(\"{label}\") }}}}</th>\n");
    }
    format!(
        "        <th scope=\"col\" [attr.aria-sort]=\"criteria().direction('{name}')\"><a [routerLink]=\"path\" [queryParams]=\"criteria().sorted('{name}')\">{{{{ t(\"{label}\") }}}}</a></th>\n"
    )
}
