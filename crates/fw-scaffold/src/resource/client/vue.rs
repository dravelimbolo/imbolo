//! Lignes des écrans Vue.

use super::super::pages::label;
use super::super::{Field, FieldType, Resource};
use super::{component, when};

pub(super) fn values(resource: &Resource) -> Vec<(&'static str, String)> {
    let each = |line: &dyn Fn(&Field) -> String| resource.fields.iter().map(line).collect();
    let components = resource.components();
    let components = components.iter().map(|name| format!("{name}, "));
    let can_write = if resource.is_public {
        "const canWrite = true;\n"
    } else {
        "const { data: session } = useSession();\nconst canWrite = computed(() => hasRole(session.value, \"admin\"));\n"
    };
    vec![
        (
            "{{vue_headers}}",
            each(&|f| format!("        <th scope=\"col\">{}</th>\n", label(&f.name))),
        ),
        (
            "{{vue_cells}}",
            each(&|f| format!("        <td>{{{{ shown(item.{}) }}}}</td>\n", f.name)),
        ),
        ("{{vue_details}}", each(&detail)),
        ("{{vue_inputs}}", each(&input)),
        ("{{vue_fields_import}}", components.collect()),
        (
            "{{vue_errors}}",
            when(
                resource.has_errors(),
                "const errors = computed(() => fieldsOf(error.value));\n",
            ),
        ),
        ("{{vue_can_write}}", can_write.to_owned()),
    ]
}

fn detail(field: &Field) -> String {
    let (name, label) = (&field.name, label(&field.name));
    format!(
        "      <div>\n        <dt>{label}</dt>\n        <dd>{{{{ shown(item.{name}) }}}}</dd>\n      </div>\n"
    )
}

fn input(field: &Field) -> String {
    let (name, label, component) = (&field.name, label(&field.name), component(field));
    let common = format!("nom=\"{name}\" libelle=\"{label}\" :valeur=\"item?.{name}\"");
    if component != "Champ" {
        return format!("    <{component} {common} />\n");
    }
    let number = if field.kind == FieldType::Integer {
        " type=\"number\" aide=\"Nombre entier\""
    } else {
        ""
    };
    let optional = if field.optional { " facultatif" } else { "" };
    format!("    <Champ {common}{number} :erreur=\"errors.{name}\"{optional} />\n")
}
