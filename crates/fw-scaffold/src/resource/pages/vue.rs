//! Pages d'une ressource à la syntaxe de Vue.
//!
//! Le gabarit reçoit des textes prêts à afficher : les valeurs absentes et les oui ou non
//! sont traités en Rust, que cette syntaxe ne remplace pas.

use super::{Field, FieldType, Resource, label, time};

const ROW: &str = "/// Élément prêt à afficher.
struct Row {
    id: i64,
{{fields}}}

impl From<{{Name}}> for Row {
    fn from({{Name}} { id, content }: {{Name}}) -> Self {
        Self {
            id,
{{values}}        }
    }
}

";
const FORM_PAGE: &str = "        let (title, action) = match id {
            Some(id) => (\"{{label}} : modification\", format!(\"{LIST}/{id}\")),
            None => (\"{{label}} : ajout\", LIST.to_owned()),
        };
        Self {
            frame,
            form,
            title,
            action,
        }
";

pub(super) fn values(resource: &Resource) -> Vec<(&'static str, String)> {
    let each =
        |line: &dyn Fn(&Field) -> String| resource.fields.iter().map(line).collect::<String>();
    let template = |name| format!("#[fw_template::vue(\"{{{{name}}}}/{name}.vue.html\")]");
    let fields = each(&|field| {
        // Une date reste une valeur : la page seule connaît le fuseau.
        let kind = if field.kind.is_time() {
            field.rust_type()
        } else {
            "String".to_owned()
        };
        format!("    {}: {kind},\n", field.name)
    });
    let row = ROW.replace("{{fields}}", &fields);
    vec![
        ("{{use_template}}", String::new()),
        ("{{template:liste}}", template("liste")),
        ("{{template:formulaire}}", template("formulaire")),
        ("{{template:suppression}}", template("suppression")),
        ("{{Item}}", "Row".to_owned()),
        (
            "{{into_items}}",
            ".into_iter().map(Row::from).collect()".to_owned(),
        ),
        ("{{into_item}}", ".into()".to_owned()),
        ("{{row}}", row.replace("{{values}}", &each(&value))),
        (
            "{{form_fields}}",
            "    title: &'static str,\n    action: String,\n".to_owned(),
        ),
        ("{{form_page}}", FORM_PAGE.to_owned()),
        (
            "{{headers}}",
            each(&|f| format!("          <th scope=\"col\">{}</th>\n", label(&f.name))),
        ),
        (
            "{{cells}}",
            each(&|f| format!("          <td>{}</td>\n", cell(f))),
        ),
        (
            "{{details}}",
            each(&|f| {
                let (label, value) = (label(&f.name), cell(f));
                format!(
                    "      <div>\n        <dt>{label}</dt>\n        <dd>{value}</dd>\n      </div>\n"
                )
            }),
        ),
        ("{{inputs}}", each(&input)),
    ]
}

fn cell(field: &Field) -> String {
    let path = format!("item.{}", field.name);
    if field.kind.is_time() {
        time(&path)
    } else {
        format!("{{{{ {path} }}}}")
    }
}

/// Valeur d'un champ, déjà en texte sauf pour une date.
fn value(field: &Field) -> String {
    let name = &field.name;
    if field.kind.is_time() {
        return format!("            {name}: content.{name},\n");
    }
    let shown = |value: &str| match field.kind {
        FieldType::Boolean => format!("if {value} {{ \"Oui\" }} else {{ \"Non\" }}.to_owned()"),
        FieldType::Integer => format!("{value}.to_string()"),
        _ => value.to_owned(),
    };
    let path = format!("content.{name}");
    let value = match (field.kind, field.optional) {
        (_, false) => shown(&path),
        (FieldType::Text, true) => {
            format!("{path}.unwrap_or_else(|| \"Non renseigné\".to_owned())")
        }
        (_, true) => {
            format!(
                "{path}.map_or_else(|| \"Non renseigné\".to_owned(), |value| {})",
                shown("value")
            )
        }
    };
    format!("            {name}: {value},\n")
}

fn input(field: &Field) -> String {
    let (name, label) = (&field.name, label(&field.name));
    let suffix = if field.optional { " facultatif" } else { "" };
    let (component, suffix) = match (field.kind, field.optional) {
        (FieldType::Text, _) => ("Champ", suffix.to_owned()),
        (FieldType::Integer, _) => (
            "Champ",
            format!(" type=\"number\" aide=\"Nombre entier\"{suffix}"),
        ),
        (FieldType::Date, _) => ("Champ", format!(" type=\"date\"{suffix}")),
        (FieldType::Instant, _) => (
            "Champ",
            format!(" type=\"datetime-local\" :aide=\"frame.zone.help()\"{suffix}"),
        ),
        (FieldType::Boolean, false) => ("Case", String::new()),
        (FieldType::Boolean, true) => ("OuiNon", String::new()),
    };
    format!("      <{component} nom=\"{name}\" libelle=\"{label}\"{suffix} />\n")
}
