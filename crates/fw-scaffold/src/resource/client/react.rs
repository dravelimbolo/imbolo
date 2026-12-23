//! Lignes des écrans React.

use super::super::pages::label;
use super::super::{Field, FieldType, Resource};
use super::{component, when};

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
            each(&|f| format!("      <th scope=\"col\">{}</th>\n", label(&f.name))),
        ),
        (
            "{{cells}}",
            each(&|f| format!("      <td>{{shown(item.{})}}</td>\n", f.name)),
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
    let (name, label) = (&field.name, label(&field.name));
    format!(
        "      <div>\n        <dt>{label}</dt>\n        <dd>{{shown(item.{name})}}</dd>\n      </div>\n"
    )
}

fn input(field: &Field) -> String {
    let (name, label, component) = (&field.name, label(&field.name), component(field));
    if component != "Champ" {
        return format!(
            "      <{component} nom=\"{name}\" libelle=\"{label}\" valeur={{item.{name}}} />\n"
        );
    }
    let mut lines = vec![format!("nom=\"{name}\""), format!("libelle=\"{label}\"")];
    if field.kind == FieldType::Integer {
        lines.extend([
            "type=\"number\"".to_owned(),
            "aide=\"Nombre entier\"".to_owned(),
        ]);
    }
    lines.push(format!("valeur={{item.{name}}}"));
    lines.push(format!("erreur={{errors.{name}}}"));
    if field.optional {
        lines.push("facultatif".to_owned());
    }
    let lines: String = lines.iter().map(|l| format!("        {l}\n")).collect();
    format!("      <Champ\n{lines}      />\n")
}
