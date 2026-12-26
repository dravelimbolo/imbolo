//! Ce que le service annonce au journal après une écriture.

use super::Resource;
use super::layout::title_field;

/// Nom de l'élément et comparaison de ses champs.
pub(super) fn values(resource: &Resource) -> [(&'static str, String); 2] {
    let title = title_field(resource);
    let title = title.map_or_else(
        // Sans nom, le journal montre le numéro de l'élément.
        || "\"\"".to_owned(),
        |field| format!("&item.content.{}", field.name),
    );
    let compared = resource.fields.iter().map(|field| {
        let name = &field.name;
        if field.is_many() {
            // L'ordre des liens ne compte pas.
            let ids = |side: &str| {
                format!("{side}.{name}.iter().collect::<std::collections::BTreeSet<_>>()")
            };
            return format!("(\"{name}\", {} != {}),\n", ids("before"), ids("after"));
        }
        format!("(\"{name}\", before.{name} != after.{name}),\n")
    });
    [
        ("{{item_title}}", title),
        ("{{compared}}", compared.collect()),
    ]
}
