//! Lignes des écrans React.

use super::super::{Field, Resource};
use super::choices::variable;
use super::{attributes, choices_list, component, displayed, search, start, when};

pub(super) fn values(resource: &Resource) -> Vec<(&'static str, String)> {
    let each = |line: &dyn Fn(&Field) -> String| resource.fields.iter().map(line).collect();
    let has_errors = resource.has_errors();
    let parameter = if has_errors {
        "{ item, errors }"
    } else {
        "{ item }"
    };
    let rights = if resource.is_public {
        "  const rights = { add: true, change: true, remove: true };\n".to_owned()
    } else {
        format!(
            "  const {{ data: session }} = useSession();\n  const rights = rightsOn(session, \"{}\");\n",
            resource.scope()
        )
    };
    let listed = |line: &dyn Fn(&Field) -> String| {
        let fields = resource.fields.iter().filter(|field| field.is_listed());
        fields.map(line).collect()
    };
    vec![
        ("{{headers}}", listed(&search::react_header)),
        (
            "{{cells}}",
            listed(&|f| format!("      <td>{{{}}}</td>\n", displayed(f))),
        ),
        (
            "{{react_display}}",
            when(resource.has_instant(), "instantInput, "),
        ),
        ("{{details}}", each(&detail)),
        ("{{inputs}}", each(&input)),
        (
            "{{fields_import}}",
            search::with_fields(resource).join(", "),
        ),
        (
            "{{errors_prop}}",
            when(has_errors, "  errors: Record<string, string>;\n"),
        ),
        ("{{errors_parameter}}", parameter.to_owned()),
        (
            "{{errors_attribute}}",
            when(has_errors, " errors={fieldsOf(send.error)}"),
        ),
        ("{{rights}}", rights),
    ]
}

fn detail(field: &Field) -> String {
    let (shown, label) = (displayed(field), field.label());
    format!(
        "      <div>\n        <dt>{{t(\"{label}\")}}</dt>\n        <dd>{{{shown}}}</dd>\n      </div>\n"
    )
}

fn input(field: &Field) -> String {
    let (name, label, component) = (&field.name, field.label(), component(field));
    if component == "Choix" {
        let (base, choices) = (field.base(), variable(field));
        let optional = if field.optional { " facultatif" } else { "" };
        return format!(
            "      <Choix nom=\"{name}\" libelle={{t(\"{label}\")}} valeur={{item.{name}}} texte={{item.{base}}} choix={{{choices}.data}} erreur={{errors.{name} ?? {choices}.error?.message}}{optional} />\n"
        );
    }
    if component == "Cases" {
        let (base, choices) = (field.base(), variable(field));
        return format!(
            "      <Cases nom=\"{name}\" libelle={{t(\"{label}\")}} valeurs={{item.{name}}} textes={{item.{base}}} choix={{{choices}.data}} erreur={{errors.{name} ?? {choices}.error?.message}} />\n"
        );
    }
    if !["Champ", "ListeDeroulante", "Zone"].contains(&component) {
        return format!(
            "      <{component} nom=\"{name}\" libelle={{t(\"{label}\")}} valeur={{{}}} />\n",
            start(field, &format!("item.{name}"), '"')
        );
    }
    let mut lines = vec![
        format!("nom=\"{name}\""),
        format!("libelle={{t(\"{label}\")}}"),
    ];
    if component == "ListeDeroulante" {
        lines.push(format!("valeurs={{{}}}", choices_list(field, '"')));
    }
    lines.extend(attributes(field));
    lines.extend(
        field
            .help()
            .map(|help| format!("aide={{{}}}", help.call('"'))),
    );
    let value = start(field, &format!("item.{name}"), '"');
    lines.push(format!("valeur={{{value}}}"));
    lines.push(format!("erreur={{errors.{name}}}"));
    if field.optional {
        lines.push("facultatif".to_owned());
    }
    let lines: String = lines.iter().map(|l| format!("        {l}\n")).collect();
    format!("      <{component}\n{lines}      />\n")
}
