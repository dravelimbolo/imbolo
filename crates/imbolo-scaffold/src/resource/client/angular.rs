//! Lignes des écrans Angular.

use super::super::{Field, Resource};
use super::choices::variable;
use super::{attributes, choices_list, component, displayed, search, start, when};

pub(super) fn values(resource: &Resource) -> Vec<(&'static str, String)> {
    let each = |line: &dyn Fn(&Field) -> String| resource.fields.iter().map(line).collect();
    let (role_import, rights) = if resource.is_public {
        (
            "",
            "  protected readonly rights = () => ({ add: true, change: true, remove: true });\n"
                .to_owned(),
        )
    } else {
        (
            "import { rightsOn } from \"../../../api/session\";\nimport { injectSession } from \"../../../app/session\";\n",
            format!(
                "  private readonly session = injectSession();\n  protected readonly rights = computed(() =>\n    rightsOn(this.session.data(), \"{}\"),\n  );\n",
                resource.scope()
            ),
        )
    };
    let listed = |line: &dyn Fn(&Field) -> String| {
        let fields = resource.fields.iter().filter(|field| field.is_listed());
        fields.map(line).collect()
    };
    vec![
        ("{{module_kebab}}", resource.module.replace('_', "-")),
        ("{{plural_kebab}}", resource.plural.replace('_', "-")),
        ("{{angular_headers}}", listed(&search::angular_header)),
        (
            "{{angular_cells}}",
            listed(&|f| format!("          <td>{{{{ {} }}}}</td>\n", displayed(f))),
        ),
        (
            "{{angular_displays}}",
            resource
                .displays()
                .iter()
                .map(|name| format!("  protected readonly {name} = {name};\n"))
                .collect(),
        ),
        (
            "{{angular_input}}",
            when(
                resource.has_instant(),
                "  protected readonly instantInput = instantInput;\n",
            ),
        ),
        ("{{angular_details}}", each(&detail)),
        ("{{angular_inputs}}", each(&input)),
        (
            "{{angular_errors}}",
            when(
                resource.has_errors(),
                "  protected readonly errors = computed(() => fieldsOf(this.send.error()));\n",
            ),
        ),
        ("{{angular_role_import}}", role_import.to_owned()),
        ("{{angular_rights}}", rights),
    ]
}

fn detail(field: &Field) -> String {
    let (shown, label) = (displayed(field), field.label());
    format!(
        "    <div>\n      <dt>{{{{ t(\"{label}\") }}}}</dt>\n      <dd>{{{{ {shown} }}}}</dd>\n    </div>\n"
    )
}

fn input(field: &Field) -> String {
    let (name, label) = (&field.name, field.label());
    let value = start(field, &format!("item?.{name}"), '\'');
    let common = format!("nom=\"{name}\" [libelle]=\"t('{label}')\" [valeur]=\"{value}\"");
    let element = match component(field) {
        "Case" => "app-case",
        "OuiNon" => "app-oui-non",
        "Cases" => {
            let (base, choices) = (field.base(), variable(field));
            return format!(
                "    <app-cases nom=\"{name}\" [libelle]=\"t('{label}')\" [valeurs]=\"item?.{name}\" [textes]=\"item?.{base}\" [choix]=\"{choices}.data()\" [erreur]=\"errors().{name} ?? {choices}.error()?.message\" />\n"
            );
        }
        "Choix" => {
            let (base, choices) = (field.base(), variable(field));
            let optional = if field.optional { " facultatif" } else { "" };
            return format!(
                "    <app-choix {common} [texte]=\"item?.{base}\" [choix]=\"{choices}.data()\" [erreur]=\"errors().{name} ?? {choices}.error()?.message\"{optional} />\n"
            );
        }
        name => {
            let kind: String = attributes(field).map(|text| format!(" {text}")).collect();
            let help = field.help();
            let help = help.map_or_else(String::new, |help| {
                format!(" [aide]=\"{}\"", help.call('\''))
            });
            let (element, choices) = match name {
                "Zone" => ("app-zone", String::new()),
                "ListeDeroulante" => {
                    let choices = choices_list(field, '\'');
                    ("app-liste-deroulante", format!(" [valeurs]=\"{choices}\""))
                }
                _ => ("app-champ", String::new()),
            };
            let optional = if field.optional { " facultatif" } else { "" };
            return format!(
                "    <{element} {common}{choices}{kind}{help} [erreur]=\"errors().{field}\"{optional} />\n",
                field = field.name
            );
        }
    };
    format!("    <{element} {common} />\n")
}
