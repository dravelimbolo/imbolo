//! Lignes des écrans Angular.

use super::super::{Field, Resource};
use super::choices::variable;
use super::{attributes, component, displayed, help, start, when};

pub(super) fn values(resource: &Resource) -> Vec<(&'static str, String)> {
    let each = |line: &dyn Fn(&Field) -> String| resource.fields.iter().map(line).collect();
    let [role_import, can_write] = if resource.is_public {
        ["", "  protected readonly canWrite = () => true;\n"]
    } else {
        [
            "import { hasRole } from \"../../../api/session\";\nimport { injectSession } from \"../../../app/session\";\n",
            "  private readonly session = injectSession();\n  protected readonly canWrite = computed(() =>\n    hasRole(this.session.data(), \"admin\"),\n  );\n",
        ]
    };
    vec![
        ("{{module_kebab}}", resource.module.replace('_', "-")),
        ("{{plural_kebab}}", resource.plural.replace('_', "-")),
        (
            "{{angular_headers}}",
            each(&|f| {
                format!(
                    "        <th scope=\"col\">{{{{ t(\"{}\") }}}}</th>\n",
                    f.label()
                )
            }),
        ),
        (
            "{{angular_cells}}",
            each(&|f| format!("          <td>{{{{ {} }}}}</td>\n", displayed(f))),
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
        ("{{angular_can_write}}", can_write.to_owned()),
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
    let value = start(field, &format!("item?.{name}"));
    let common = format!("nom=\"{name}\" [libelle]=\"t('{label}')\" [valeur]=\"{value}\"");
    let element = match component(field) {
        "Case" => "app-case",
        "OuiNon" => "app-oui-non",
        "Choix" => {
            let (base, choices) = (field.base(), variable(field));
            let optional = if field.optional { " facultatif" } else { "" };
            return format!(
                "    <app-choix {common} [texte]=\"item?.{base}\" [choix]=\"{choices}.data()\" [erreur]=\"errors().{name} ?? {choices}.error()?.message\"{optional} />\n"
            );
        }
        _ => {
            let kind: String = attributes(field).map(|text| format!(" {text}")).collect();
            let help =
                help(field).map_or_else(String::new, |text| format!(" [aide]=\"t('{text}')\""));
            let optional = if field.optional { " facultatif" } else { "" };
            return format!(
                "    <app-champ {common}{kind}{help} [erreur]=\"errors().{name}\"{optional} />\n"
            );
        }
    };
    format!("    <{element} {common} />\n")
}
