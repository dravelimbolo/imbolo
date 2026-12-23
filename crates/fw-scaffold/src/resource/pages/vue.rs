//! Pages d'une ressource à la syntaxe de Vue.

use super::{Field, FieldType, Resource, displayed, text};

const FORM_PAGE: &str = "        let (title, action) = match id {
            Some(id) => (frame.t(\"modification\"), format!(\"{LIST}/{id}\")),
            None => (frame.t(\"ajout\"), LIST.to_owned()),
        };
        let title = format!(\"{} : {title}\", frame.t(\"{{label}}\"));
        Self {
            frame,
            form,
            {{choices_field}}title,
            action,
        }
";

pub(super) fn values(resource: &Resource) -> Vec<(&'static str, String)> {
    let each = |line: &dyn Fn(&Field) -> String| resource.fields.iter().map(line).collect();
    let template = |name| format!("#[fw_template::vue(\"{{{{name}}}}/{name}.vue.html\")]");
    vec![
        ("{{use_template}}", String::new()),
        ("{{template:liste}}", template("liste")),
        ("{{template:formulaire}}", template("formulaire")),
        ("{{template:suppression}}", template("suppression")),
        (
            "{{form_fields}}",
            "    title: String,\n    action: String,\n".to_owned(),
        ),
        ("{{form_page}}", FORM_PAGE.to_owned()),
        (
            "{{headers}}",
            each(&|f| format!("          <th scope=\"col\">{}</th>\n", text(f))),
        ),
        (
            "{{cells}}",
            each(&|f| format!("          <td>{}</td>\n", displayed(f))),
        ),
        (
            "{{details}}",
            each(&|f| {
                let (label, value) = (text(f), displayed(f));
                format!(
                    "      <div>\n        <dt>{label}</dt>\n        <dd>{value}</dd>\n      </div>\n"
                )
            }),
        ),
        ("{{inputs}}", each(&input)),
    ]
}

fn input(field: &Field) -> String {
    let (name, label) = (&field.name, field.label());
    let suffix = if field.optional { " facultatif" } else { "" };
    let (component, suffix) = match (field.kind, field.optional) {
        (FieldType::Boolean, false) => ("Case", String::new()),
        (FieldType::Boolean, true) => ("OuiNon", String::new()),
        (FieldType::Link, _) => ("Choix", format!(" :choix=\"choices.{name}\"{suffix}")),
        _ => {
            let kind = match field.kind {
                FieldType::Integer => " type=\"number\" :aide=\"frame.t('Nombre entier')\"",
                FieldType::Date => " type=\"date\"",
                FieldType::Instant => {
                    " type=\"datetime-local\" :aide=\"frame.t(frame.zone.help())\""
                }
                FieldType::Text | FieldType::Boolean | FieldType::Link => "",
            };
            ("Champ", format!("{kind}{suffix}"))
        }
    };
    format!("      <{component} nom=\"{name}\" :libelle=\"frame.t('{label}')\"{suffix} />\n")
}
