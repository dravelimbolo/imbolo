//! Lignes des écrans React.

use super::super::pages::label;
use super::super::{Field, Resource};
use super::{attributes, component, display, help, start, when};

pub(super) fn values(resource: &Resource) -> Vec<(&'static str, String)> {
    let each = |line: &dyn Fn(&Field) -> String| resource.fields.iter().map(line).collect();
    let has_errors = resource.has_errors();
    let parameter = if has_errors {
        "{ item, errors }"
    } else {
        "{ item }"
    };
    let can_write = if resource.is_public {
        "  const canWrite = true;\n"
    } else {
        "  const { data: session } = useSession();\n  const canWrite = hasRole(session, \"admin\");\n"
    };
    vec![
        (
            "{{headers}}",
            each(&|f| {
                format!(
                    "      <th scope=\"col\">{{t(\"{}\")}}</th>\n",
                    label(&f.name)
                )
            }),
        ),
        (
            "{{cells}}",
            each(&|f| format!("      <td>{{{}(item.{})}}</td>\n", display(f), f.name)),
        ),
        (
            "{{react_display}}",
            when(resource.has_instant(), "instantInput, "),
        ),
        ("{{details}}", each(&detail)),
        ("{{inputs}}", each(&input)),
        ("{{fields_import}}", resource.components().join(", ")),
        (
            "{{errors_prop}}",
            when(has_errors, "  errors: Record<string, string>;\n"),
        ),
        ("{{errors_parameter}}", parameter.to_owned()),
        (
            "{{errors_attribute}}",
            when(has_errors, " errors={fieldsOf(send.error)}"),
        ),
        ("{{can_write}}", can_write.to_owned()),
    ]
}

fn detail(field: &Field) -> String {
    let shown = display(field);
    let (name, label) = (&field.name, label(&field.name));
    format!(
        "      <div>\n        <dt>{{t(\"{label}\")}}</dt>\n        <dd>{{{shown}(item.{name})}}</dd>\n      </div>\n"
    )
}

fn input(field: &Field) -> String {
    let (name, label, component) = (&field.name, label(&field.name), component(field));
    if component != "Champ" {
        return format!(
            "      <{component} nom=\"{name}\" libelle={{t(\"{label}\")}} valeur={{item.{name}}} />\n"
        );
    }
    let mut lines = vec![
        format!("nom=\"{name}\""),
        format!("libelle={{t(\"{label}\")}}"),
    ];
    lines.extend(attributes(field).map(ToOwned::to_owned));
    lines.extend(help(field).map(|text| format!("aide={{t(\"{text}\")}}")));
    let value = start(field, &format!("item.{name}"));
    lines.push(format!("valeur={{{value}}}"));
    lines.push(format!("erreur={{errors.{name}}}"));
    if field.optional {
        lines.push("facultatif".to_owned());
    }
    let lines: String = lines.iter().map(|l| format!("        {l}\n")).collect();
    format!("      <Champ\n{lines}      />\n")
}
