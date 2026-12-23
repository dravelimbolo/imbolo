//! Pages d'une ressource, ajoutées si le projet a des écrans rendus par le serveur.

use std::path::Path;

use fw_manifest::Layout;

use super::{Field, FieldType, Resource};
use crate::ScaffoldError;
use crate::workspace::Workspace;

macro_rules! template {
    ($name:literal) => {
        include_str!(concat!("../../templates/resource/pages/", $name))
    };
}

const CONTROLLER: &str = template!("pages.rs.txt");
const TEST: &str = template!("test.rs.txt");
const SCREENS: [(&str, &str); 3] = [
    ("liste", template!("liste.html")),
    ("formulaire", template!("formulaire.html")),
    ("suppression", template!("suppression.html")),
];

const SIGN_IN: &str = "    app.login_as_administrator().await;\n";
const ACCESS_TEST: &str = r#"
#[tokio::test]
async fn applique_les_droits_de_l_api() {
    let mut app = App::start();
    let refused = app.page(PAGES).await;
    assert_eq!(refused.status, 303);
    assert!(refused.location.starts_with("/auth/pages/connexion?suite="));

    let email = App::unique_email();
    let password = "une phrase assez longue";
    app.register(&email, password).await;
    assert_eq!(app.login(&email, password).await, 200);
    let list = app.page(PAGES).await;
    assert_eq!(list.status, 200);
    assert!(!list.body.contains("Ajouter un élément"));
    assert_eq!(app.submit(PAGES, FIELDS).await.status, 403);
}
"#;

/// Remplit les lignes que l'API partage avec les pages, ou les retire.
pub(super) fn share(text: &str, has_pages: bool) -> String {
    let lines = [
        ("{{askama}}", "askama.workspace = true\n"),
        ("{{shared}}", "pub(super) "),
    ];
    lines.iter().fold(text.to_owned(), |text, (from, to)| {
        text.replace(from, if has_pages { to } else { "" })
    })
}

/// Écrit les pages, leurs gabarits et leur test.
pub(super) fn write(
    workspace: &mut Workspace<'_>,
    resource: &Resource,
    layout: Layout,
    fill: impl Fn(&str) -> String,
) -> Result<(), ScaffoldError> {
    let name = resource.snake_name();
    let module = Path::new("modules").join(&resource.module);
    let directory = module.join("src").join(layout.http);
    let controller = format!("{name}_pages");
    let file = directory.join(format!("{controller}.rs"));
    workspace.create(&file, &fill(CONTROLLER))?;
    workspace.declare(&directory.join("mod.rs"), &controller, "URL publiques.")?;
    for (screen, template) in SCREENS {
        let path = module.join(format!("templates/{name}/{screen}.html"));
        workspace.create(&path, &fill(template))?;
    }
    let test = format!("app/tests/{}_{}_pages.rs", resource.module, resource.plural);
    workspace.create(Path::new(&test), &fill(TEST))
}

/// Valeurs propres aux pages. Elles contiennent des noms à remplir ensuite.
pub(super) fn values(resource: &Resource) -> Vec<(&'static str, String)> {
    let fields = &resource.fields;
    let each = |line: &dyn Fn(&Field) -> String| fields.iter().map(line).collect::<String>();
    let sample: Vec<_> = fields
        .iter()
        .map(|field| format!("(\"{}\", \"{}\")", field.name, field.form_sample()))
        .collect();
    let access_test = if resource.is_public { "" } else { ACCESS_TEST };
    let sign_in = if resource.is_public { "" } else { SIGN_IN };
    vec![
        ("{{title}}", label(&resource.plural)),
        ("{{label}}", label(&resource.snake_name())),
        ("{{form_sample}}", sample.join(", ")),
        ("{{form_values}}", each(&form_value)),
        (
            "{{headers}}",
            each(&|f| format!("      <th scope=\"col\">{}</th>\n", label(&f.name))),
        ),
        (
            "{{cells}}",
            each(&|f| format!("      <td>{}</td>\n", displayed(f))),
        ),
        (
            "{{details}}",
            each(&|f| {
                let (label, value) = (label(&f.name), displayed(f));
                format!("  <div>\n    <dt>{label}</dt>\n    <dd>{value}</dd>\n  </div>\n")
            }),
        ),
        ("{{inputs}}", each(&input)),
        ("{{invalid_page}}", invalid_page(fields)),
        ("{{access_page_test}}", access_test.to_owned()),
        ("{{sign_in}}", sign_in.to_owned()),
    ]
}

/// `ligne_tarif` devient `Ligne tarif`.
pub(super) fn label(name: &str) -> String {
    let text = name.replace('_', " ");
    let mut letters = text.chars();
    let first = letters.next().map(|letter| letter.to_ascii_uppercase());
    first.into_iter().chain(letters).collect()
}

fn form_value(field: &Field) -> String {
    let name = &field.name;
    let value = match (field.kind, field.optional) {
        (FieldType::Text, false) => format!("content.{name}"),
        (FieldType::Text, true) => format!("content.{name}.unwrap_or_default()"),
        (_, false) => format!("content.{name}.to_string()"),
        (_, true) => {
            format!("content.{name}.map(|value| value.to_string()).unwrap_or_default()")
        }
    };
    format!("(\"{name}\", {value}),\n")
}

fn displayed(field: &Field) -> String {
    let value = |name: &str| match field.kind {
        FieldType::Boolean => format!("{{% if *{name} %}}Oui{{% else %}}Non{{% endif %}}"),
        FieldType::Text | FieldType::Integer => format!("{{{{ {name} }}}}"),
    };
    let path = format!("item.content.{}", field.name);
    if field.optional {
        let some = value("value");
        return format!(
            "{{% if let Some(value) = &{path} %}}{some}{{% else %}}Non renseigné{{% endif %}}"
        );
    }
    value(&path).replace("*item", "item")
}

fn input(field: &Field) -> String {
    let (name, label) = (&field.name, label(&field.name));
    let suffix = if field.optional { ", requis=false" } else { "" };
    let call = match (field.kind, field.optional) {
        (FieldType::Text, _) => format!("champ(form, \"{name}\", \"{label}\"{suffix})"),
        (FieldType::Integer, _) => {
            format!(
                "champ(form, \"{name}\", \"{label}\", \"number\", aide=\"Nombre entier\"{suffix})"
            )
        }
        (FieldType::Boolean, false) => format!("case(form, \"{name}\", \"{label}\")"),
        (FieldType::Boolean, true) => format!("oui_non(form, \"{name}\", \"{label}\")"),
    };
    format!("  {{% call ui::{call} %}}{{% endcall %}}\n")
}

/// Une saisie refusée revient avec l'erreur du champ. Sans champ obligatoire, rien à refuser.
fn invalid_page(fields: &[Field]) -> String {
    let is_checked = |field: &&Field| !field.optional && field.kind != FieldType::Boolean;
    let Some(field) = fields.iter().find(is_checked) else {
        return String::new();
    };
    let name = &field.name;
    format!(
        "\n#[tokio::test]\nasync fn reaffiche_une_saisie_refusee() {{\n    let mut app = App::start();\n{{{{sign_in}}}}    let fields = FIELDS.iter().map(|(name, value)| {{\n        let is_emptied = *name == \"{name}\";\n        (*name, if is_emptied {{ \"\" }} else {{ *value }})\n    }});\n    let refused = app.submit(PAGES, &fields.collect::<Vec<_>>()).await;\n    assert_eq!(refused.status, 422);\n    assert!(refused.body.contains(\"id=\\\"{name}-erreur\\\"\"), \"{{}}\", refused.body);\n}}\n"
    )
}
