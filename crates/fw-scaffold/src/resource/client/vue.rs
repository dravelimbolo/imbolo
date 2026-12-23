//! Lignes des écrans Vue.

use super::super::{Field, FieldType, Resource};
use super::choices::{load_error, variable};
use super::{attributes, component, displayed, help, start, when};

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
            each(&|f| {
                format!(
                    "        <th scope=\"col\">{{{{ t(\"{}\") }}}}</th>\n",
                    f.label()
                )
            }),
        ),
        (
            "{{vue_cells}}",
            each(&|f| format!("        <td>{{{{ {} }}}}</td>\n", displayed(f))),
        ),
        ("{{vue_details}}", each(&detail)),
        ("{{vue_inputs}}", each(&input)),
        ("{{components_import}}", components.collect()),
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
    let (shown, label) = (displayed(field), field.label());
    format!(
        "      <div>\n        <dt>{{{{ t(\"{label}\") }}}}</dt>\n        <dd>{{{{ {shown} }}}}</dd>\n      </div>\n"
    )
}

fn input(field: &Field) -> String {
    let (name, label, component) = (&field.name, field.label(), component(field));
    let value = start(field, &format!("item?.{name}"));
    let common = format!("nom=\"{name}\" :libelle=\"t('{label}')\" :valeur=\"{value}\"");
    if component == "Choix" {
        let (base, choices, error) = (field.base(), variable(field), load_error(field));
        let optional = if field.optional { " facultatif" } else { "" };
        return format!(
            "    <Choix {common} :texte=\"item?.{base}\" :choix=\"{choices}\" :erreur=\"errors.{name} ?? {error}?.message\"{optional} />\n"
        );
    }
    if component != "Champ" {
        return format!("    <{component} {common} />\n");
    }
    let kind: String = attributes(field).map(|text| format!(" {text}")).collect();
    let help = help(field).map_or_else(String::new, |text| format!(" :aide=\"t('{text}')\""));
    // Vue ne pose pas l'attribut value, d'où le navigateur déduirait les secondes admises.
    let step = if field.kind == FieldType::Instant {
        " step=\"any\""
    } else {
        ""
    };
    let optional = if field.optional { " facultatif" } else { "" };
    format!("    <Champ {common}{kind}{help}{step} :erreur=\"errors.{name}\"{optional} />\n")
}
