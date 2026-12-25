//! Lignes des écrans Vue.

use super::super::{Field, FieldType, Resource};
use super::choices::{load_error, variable};
use super::{attributes, choices_list, component, displayed, search, start, when};

pub(super) fn values(resource: &Resource) -> Vec<(&'static str, String)> {
    let each = |line: &dyn Fn(&Field) -> String| resource.fields.iter().map(line).collect();
    let components = resource.components();
    let components = components.iter().map(|name| format!("{name}, "));
    let rights = if resource.is_public {
        "const rights = { add: true, change: true, remove: true };\n".to_owned()
    } else {
        format!(
            "const {{ data: session }} = useSession();\nconst rights = computed(() => rightsOn(session.value, \"{}\"));\n",
            resource.scope()
        )
    };
    let listed = |line: &dyn Fn(&Field) -> String| {
        let fields = resource.fields.iter().filter(|field| field.is_listed());
        fields.map(line).collect()
    };
    vec![
        ("{{vue_headers}}", listed(&search::vue_header)),
        (
            "{{vue_cells}}",
            listed(&|f| format!("        <td>{{{{ {} }}}}</td>\n", displayed(f))),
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
        ("{{vue_rights}}", rights),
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
    let value = start(field, &format!("item?.{name}"), '\'');
    let common = format!("nom=\"{name}\" :libelle=\"t('{label}')\" :valeur=\"{value}\"");
    if component == "Choix" {
        let (base, choices, error) = (field.base(), variable(field), load_error(field));
        let optional = if field.optional { " facultatif" } else { "" };
        return format!(
            "    <Choix {common} :texte=\"item?.{base}\" :choix=\"{choices}\" :erreur=\"errors.{name} ?? {error}?.message\"{optional} />\n"
        );
    }
    if component == "Cases" {
        let (base, choices, error) = (field.base(), variable(field), load_error(field));
        return format!(
            "    <Cases nom=\"{name}\" :libelle=\"t('{label}')\" :valeurs=\"item?.{name}\" :textes=\"item?.{base}\" :choix=\"{choices}\" :erreur=\"errors.{name} ?? {error}?.message\" />\n"
        );
    }
    if !["Champ", "ListeDeroulante", "Zone"].contains(&component) {
        return format!("    <{component} {common} />\n");
    }
    let kind: String = attributes(field).map(|text| format!(" {text}")).collect();
    let help = field.help();
    let help = help.map_or_else(String::new, |help| {
        format!(" :aide=\"{}\"", help.call('\''))
    });
    let choices = if component == "ListeDeroulante" {
        format!(" :valeurs=\"{}\"", choices_list(field, '\''))
    } else {
        String::new()
    };
    // Vue ne pose pas l'attribut value, d'où le navigateur déduirait les secondes admises.
    let step = if field.kind == FieldType::Instant {
        " step=\"any\""
    } else {
        ""
    };
    let optional = if field.optional { " facultatif" } else { "" };
    format!(
        "    <{component} {common}{choices}{kind}{help}{step} :erreur=\"errors.{name}\"{optional} />\n"
    )
}
