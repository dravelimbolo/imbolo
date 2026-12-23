//! Pages d'une ressource, ajoutées si le projet a des écrans rendus par le serveur.

mod vue;

use std::path::Path;

use fw_manifest::{InterfaceKind, Layout, Manifest, TemplateSyntax};

use super::{Field, FieldType, Resource};
use crate::ScaffoldError;
use crate::interface::TRANSLATOR;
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

const VUE_SCREENS: [(&str, &str); 3] = [
    ("liste", template!("vue/liste.vue.html")),
    ("formulaire", template!("vue/formulaire.vue.html")),
    ("suppression", template!("vue/suppression.vue.html")),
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
pub(super) fn share(text: &str, syntax: Option<TemplateSyntax>) -> String {
    let has_pages = syntax.is_some();
    let is_vue = syntax == Some(TemplateSyntax::Vue);
    let lines = [
        ("{{askama}}", "askama.workspace = true\n", has_pages),
        ("{{translator}}", "fw-template.workspace = true\n", is_vue),
        ("{{shared}}", "pub(super) ", has_pages),
    ];
    let lines = lines.iter();
    lines.fold(text.to_owned(), |text, (from, to, is_kept)| {
        text.replace(from, if *is_kept { to } else { "" })
    })
}

/// Syntaxe des pages d'une ressource, ou `None` sans pages du serveur.
///
/// Un module garde celle avec laquelle il a été créé, même venu d'un autre projet.
pub(super) fn syntax(
    workspace: &Workspace<'_>,
    manifest: &Manifest,
    module: &str,
) -> Result<Option<TemplateSyntax>, ScaffoldError> {
    if !manifest.has_interface(InterfaceKind::Server) {
        return Ok(None);
    }
    if !manifest.modules().contains_key(module) {
        return Ok(Some(manifest.template_syntax()));
    }
    let package = workspace.read(&Path::new("modules").join(module).join("Cargo.toml"))?;
    Ok(Some(if package.contains(TRANSLATOR) {
        TemplateSyntax::Vue
    } else {
        TemplateSyntax::Askama
    }))
}

/// Écrit les pages, leurs gabarits et leur test.
pub(super) fn write(
    workspace: &mut Workspace<'_>,
    resource: &Resource,
    layout: Layout,
    syntax: TemplateSyntax,
    fill: impl Fn(&str) -> String,
) -> Result<(), ScaffoldError> {
    let name = resource.snake_name();
    let is_vue = syntax == TemplateSyntax::Vue;
    // Remplies avant les noms communs, qu'elles contiennent.
    let own = if is_vue {
        vue::values(resource)
    } else {
        values(resource)
    };
    let fill = |template: &str| {
        let text = own.iter().fold(template.to_owned(), |text, (from, to)| {
            text.replace(from, to)
        });
        fill(&text)
    };
    let (screens, extension) = if is_vue {
        (VUE_SCREENS, "vue.html")
    } else {
        (SCREENS, "html")
    };
    let module = Path::new("modules").join(&resource.module);
    let directory = module.join("src").join(layout.http);
    let controller = format!("{name}_pages");
    let file = directory.join(format!("{controller}.rs"));
    workspace.create(&file, &fill(CONTROLLER))?;
    workspace.declare(&directory.join("mod.rs"), &controller, "URL publiques.")?;
    for (screen, template) in screens {
        let path = module.join(format!("templates/{name}/{screen}.{extension}"));
        workspace.create(&path, &fill(template))?;
    }
    let test = format!("app/tests/{}_{}_pages.rs", resource.module, resource.plural);
    workspace.create(Path::new(&test), &fill(TEST))
}

/// Gabarit de chaque page et valeurs qu'il affiche, avec Askama.
fn values(resource: &Resource) -> Vec<(&'static str, String)> {
    let each = |line: &dyn Fn(&Field) -> String| resource.fields.iter().map(line).collect();
    let template =
        |name| format!("#[derive(Template)]\n#[template(path = \"{{{{name}}}}/{name}.html\")]");
    vec![
        ("{{use_template}}", "use askama::Template;\n".to_owned()),
        ("{{template:liste}}", template("liste")),
        ("{{template:formulaire}}", template("formulaire")),
        ("{{template:suppression}}", template("suppression")),
        ("{{Item}}", "{{Name}}".to_owned()),
        ("{{into_items}}", String::new()),
        ("{{into_item}}", String::new()),
        ("{{row}}", String::new()),
        ("{{form_fields}}", "    id: Option<i64>,\n".to_owned()),
        (
            "{{form_page}}",
            "        Self { frame, form, id }\n".to_owned(),
        ),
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
    ]
}

/// Valeurs communes aux deux syntaxes. Elles contiennent des noms à remplir ensuite.
pub(super) fn common(resource: &Resource) -> Vec<(&'static str, String)> {
    let fields = &resource.fields;
    let each = |line: &dyn Fn(&Field) -> String| fields.iter().map(line).collect::<String>();
    let sample: Vec<_> = fields
        .iter()
        .map(|field| format!("(\"{}\", \"{}\")", field.name, field.form_sample()))
        .collect();
    let access_test = if resource.is_public { "" } else { ACCESS_TEST };
    let sign_in = if resource.is_public { "" } else { SIGN_IN };
    let has_instant = fields.iter().any(|field| field.kind == FieldType::Instant);
    let [argument, parameter] = if has_instant {
        [", &frame.zone", ", zone: &fw_runtime::time::Zone"]
    } else {
        ["", ""]
    };
    vec![
        ("{{zone_argument}}", argument.to_owned()),
        ("{{zone_parameter}}", parameter.to_owned()),
        ("{{title}}", label(&resource.plural)),
        ("{{label}}", label(&resource.snake_name())),
        ("{{form_sample}}", sample.join(", ")),
        ("{{form_values}}", each(&form_value)),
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
        (FieldType::Instant, false) => format!("zone.input(content.{name})"),
        (FieldType::Instant, true) => {
            format!("content.{name}.map(|value| zone.input(value)).unwrap_or_default()")
        }
        (_, false) => format!("content.{name}.to_string()"),
        (_, true) => {
            format!("content.{name}.map(|value| value.to_string()).unwrap_or_default()")
        }
    };
    format!("(\"{name}\", {value}),\n")
}

/// Date ou heure, dans le fuseau du projet. Convient aussi à une valeur absente.
fn time(path: &str) -> String {
    format!("{{{{ frame.zone.shown({path}) }}}}")
}

fn displayed(field: &Field) -> String {
    if field.kind.is_time() {
        return time(&format!("item.content.{}", field.name));
    }
    let value = |name: &str| match field.kind {
        FieldType::Boolean => format!("{{% if *{name} %}}Oui{{% else %}}Non{{% endif %}}"),
        _ => format!("{{{{ {name} }}}}"),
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
        (FieldType::Date, _) => format!("champ(form, \"{name}\", \"{label}\", \"date\"{suffix})"),
        (FieldType::Instant, _) => format!(
            "champ(form, \"{name}\", \"{label}\", \"datetime-local\", aide=frame.zone.help(){suffix})"
        ),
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
