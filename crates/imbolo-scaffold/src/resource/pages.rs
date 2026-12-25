//! Pages d'une ressource, ajoutées si le projet a des écrans rendus par le serveur.

mod layout;
mod vue;

use std::path::Path;

use imbolo_manifest::{InterfaceKind, Layout, Manifest, TemplateSyntax};

use super::{Field, FieldType, Resource, TextFormat, files, rules, search};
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
const TABLE: &str = template!("tableau.html");
const GRID: &str = template!("grille.html");
const SCREENS: &[(&str, &str)] = &[
    ("fiche", template!("fiche.html")),
    ("liste", template!("liste.html")),
    ("formulaire", template!("formulaire.html")),
    ("suppression", template!("suppression.html")),
];

/// Page d'un fichier joint, ajoutée si la ressource en a un.
const FILE_SCREEN: (&str, &str) = ("fichier", template!("fichier.html"));
const VUE_FILE_SCREEN: (&str, &str) = ("fichier", template!("vue/fichier.vue.html"));

const VUE_SCREENS: &[(&str, &str)] = &[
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

    let link = format!("href=\"{PAGES}\"");
    app.login_as_member(&[]).await;
    assert_eq!(app.page(PAGES).await.status, 403);
    assert!(!app.page("/").await.body.contains(&link));

    app.login_as_member(&["{{module}}.{{plural}}.voir"]).await;
    let list = app.page(PAGES).await;
    assert_eq!(list.status, 200);
    assert!(list.body.contains(&link));
    assert!(!list.body.contains("Ajouter un élément"));
    assert_eq!(app.submit(PAGES, &[]).await.status, 403);
}
"#;

/// Remplit les lignes que l'API partage avec les pages, ou les retire.
pub(super) fn share(text: &str, syntax: Option<TemplateSyntax>) -> String {
    let has_pages = syntax.is_some();
    let is_vue = syntax == Some(TemplateSyntax::Vue);
    let lines = [
        ("{{askama}}", "askama.workspace = true\n", has_pages),
        (
            "{{translator}}",
            "imbolo-template.workspace = true\n",
            is_vue,
        ),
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
    let (screens, file, extension) = if is_vue {
        (VUE_SCREENS, VUE_FILE_SCREEN, "vue.html")
    } else {
        (SCREENS, FILE_SCREEN, "html")
    };
    let own_file = (!resource.files.is_empty()).then_some(file);
    let module = Path::new("modules").join(&resource.module);
    let directory = module.join("src").join(layout.http);
    let controller = format!("{name}_pages");
    let file = directory.join(format!("{controller}.rs"));
    workspace.create(&file, &fill(CONTROLLER))?;
    workspace.declare(&directory.join("mod.rs"), &controller, "URL publiques.")?;
    for (screen, template) in screens.iter().copied().chain(own_file) {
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
    let listed = |line: &dyn Fn(&Field) -> String| {
        let columns = layout::columns(resource).into_iter();
        columns.map(line).collect()
    };
    vec![
        ("{{use_template}}", "use askama::Template;\n".to_owned()),
        (
            "{{items}}",
            if resource.files.is_empty() {
                TABLE
            } else {
                GRID
            }
            .to_owned(),
        ),
        ("{{template:liste}}", template("liste")),
        ("{{template:fiche}}", template("fiche")),
        ("{{template:formulaire}}", template("formulaire")),
        ("{{template:suppression}}", template("suppression")),
        ("{{form_fields}}", "    id: Option<i64>,\n".to_owned()),
        (
            "{{form_page}}",
            "        Self { frame, form, {{choices_field}}id }\n".to_owned(),
        ),
        (
            "{{headers}}",
            listed(&|f| {
                let (name, label) = (&f.name, text(f));
                if search::is_sortable(f) {
                    format!(
                        "      <th scope=\"col\" aria-sort=\"{{{{ list.direction(\"{name}\") }}}}\"><a href=\"{{{{ list.sorted(\"{name}\") }}}}\">{label}</a></th>\n"
                    )
                } else {
                    format!("      <th scope=\"col\">{label}</th>\n")
                }
            }),
        ),
        ("{{cells}}", cells(resource)),
        ("{{picture}}", picture(resource)),
        ("{{sheet_picture}}", sheet_picture(resource)),
        ("{{sheet_texts}}", sheet_texts(resource)),
        ("{{sheet_details}}", sheet_details(resource)),
        (
            "{{details}}",
            each(&|f| {
                let (label, value) = (text(f), displayed(f));
                format!("  <div>\n    <dt>{label}</dt>\n    <dd>{value}</dd>\n  </div>\n")
            }),
        ),
        ("{{inputs}}", each(&input)),
        ("{{filter_form}}", filter_form(resource)),
        files::page(resource, &template("fichier")),
    ]
}

/// La première colonne nomme l'élément et ouvre sa fiche.
fn cells(resource: &Resource) -> String {
    let columns = layout::columns(resource).into_iter().enumerate();
    let cells = columns.map(|(index, field)| {
        let value = displayed(field);
        if index == 0 {
            format!("      <th scope=\"row\"><a href=\"/{{{{module}}}}/pages/{{{{plural}}}}/{{{{ item.id }}}}/fiche\">{value}</a></th>\n")
        } else {
            format!("      <td>{value}</td>\n")
        }
    });
    cells.collect()
}

/// Fichier montré comme image d'un élément, avec son adresse.
fn picture(resource: &Resource) -> String {
    let file = resource.files.first();
    let line = |name: &str| {
        format!(
            "frame.image(item.{name}, \"/api/v1/{{{{module}}}}/{{{{plural}}}}/\" ~ item.id ~ \"/fichiers/{name}\")"
        )
    };
    file.map(|file| line(&file.name)).unwrap_or_default()
}

fn sheet_picture(resource: &Resource) -> String {
    if resource.files.is_empty() {
        return String::new();
    }
    format!(
        "  {{% call ui::image({}) %}}{{% endcall %}}\n",
        picture(resource)
    )
}

fn sheet_texts(resource: &Resource) -> String {
    let texts = layout::long_texts(resource);
    let texts = texts.map(|field| {
        let name = &field.name;
        let is_known = if field.optional {
            format!("item.content.{name}.is_some()")
        } else {
            format!("!item.content.{name}.is_empty()")
        };
        format!(
            "    {{% if {is_known} %}}<p class=\"fiche-recit\">{}</p>{{% endif %}}\n",
            displayed(field)
        )
    });
    texts.collect()
}

fn sheet_details(resource: &Resource) -> String {
    let line = |label: String, value: String| {
        format!("      <div><dt>{label}</dt><dd>{value}</dd></div>\n")
    };
    let fields = layout::details(resource).map(|field| line(text(field), displayed(field)));
    let files = files_line(
        resource,
        "      <div><dt>{label}</dt><dd><a href=\"/{{module}}/pages/{{plural}}/{{ item.id }}/{name}\">{{ frame.file(item.{name}) }}</a></dd></div>\n",
    );
    let lines: String = fields.chain([files]).collect();
    if lines.is_empty() {
        return lines;
    }
    format!("    <dl class=\"valeurs\">\n{lines}    </dl>\n")
}

/// Une ligne par fichier joint. `{name}` et `{label}` sont remplis.
fn files_line(resource: &Resource, line: &str) -> String {
    let files = resource.files.iter();
    let lines = files.map(|file| {
        line.replace("{name}", &file.name)
            .replace("{label}", &translated(&file.label()))
    });
    lines.collect()
}

/// Valeurs communes aux deux syntaxes. Elles contiennent des noms à remplir ensuite.
pub(super) fn common(resource: &Resource) -> Vec<(&'static str, String)> {
    let fields = &resource.fields;
    let each = |line: &dyn Fn(&Field) -> String| fields.iter().map(line).collect::<String>();
    let access_test = if resource.is_public { "" } else { ACCESS_TEST };
    let sign_in = if resource.is_public { "" } else { SIGN_IN };
    let has_instant = fields.iter().any(|field| field.kind == FieldType::Instant);
    let [argument, parameter] = if has_instant {
        [", &frame.zone", ", zone: &imbolo_runtime::time::Zone"]
    } else {
        ["", ""]
    };
    // Une grille d'images mène à la fiche, qui porte les actions.
    let has_row_actions = resource.files.is_empty();
    let row = |line: &str| if has_row_actions { line } else { "" }.to_owned();
    let sheet_class = if has_row_actions {
        ""
    } else {
        " fiche-illustree"
    };
    let sheet_facts = if has_row_actions {
        String::new()
    } else {
        format!(
            "    <div class=\"fiche-tarif\">\n{}    </div>\n",
            layout::summary(resource, "      ")
        )
    };
    vec![
        ("{{item_title}}", layout::title(resource)),
        ("{{card_facts}}", layout::summary(resource, "      ")),
        ("{{sheet_class}}", sheet_class.to_owned()),
        ("{{sheet_facts}}", sheet_facts),
        (
            "{{row_members}}",
            row("    can_update: bool,\n    can_delete: bool,\n"),
        ),
        (
            "{{row_rights}}",
            row(
                "    let can_update = frame.allows(UPDATE);\n    let can_delete = frame.allows(DELETE);\n",
            ),
        ),
        (
            "{{row_values}}",
            row("        can_update,\n        can_delete,\n"),
        ),
        ("{{zone_argument}}", argument.to_owned()),
        ("{{zone_parameter}}", parameter.to_owned()),
        ("{{title}}", resource.title()),
        ("{{label}}", resource.label()),
        ("{{form_values}}", each(&form_value)),
        ("{{invalid_page}}", invalid_page(fields)),
        ("{{access_page_test}}", access_test.to_owned()),
        ("{{sign_in}}", sign_in.to_owned()),
    ]
}

/// Formulaire d'un nouvel élément, avec les valeurs `default`.
pub(super) fn start(resource: &Resource) -> (&'static str, String) {
    let values = resource.fields.iter().filter_map(|field| {
        let value = field.details.default.as_ref()?;
        Some(format!("(\"{}\", \"{value}\")", field.name))
    });
    let values: Vec<_> = values.collect();
    let form = if values.is_empty() {
        "FormState::default()".to_owned()
    } else {
        format!("FormState::filled([{}])", values.join(", "))
    };
    ("{{form_start}}", form)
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
        (FieldType::Links, _) => {
            format!(
                "content.{name}.iter().map(ToString::to_string).collect::<Vec<_>>().join(\",\")"
            )
        }
        (_, false) => format!("content.{name}.to_string()"),
        (_, true) => {
            format!("content.{name}.map(|value| value.to_string()).unwrap_or_default()")
        }
    };
    format!("(\"{name}\", {value}),\n")
}

/// Libellé traduit, dans une page.
fn text(field: &Field) -> String {
    translated(&field.label())
}

fn translated(label: &str) -> String {
    format!("{{{{ frame.t(\"{label}\") }}}}")
}

/// Valeur affichée. Un texte ou un nombre l'est tel quel : une donnée n'est pas traduite.
fn displayed(field: &Field) -> String {
    if field.target.is_some() {
        return format!("{{{{ frame.shown(item.links.{}) }}}}", field.base());
    }
    let path = format!("item.content.{}", field.name);
    if field.is_format(TextFormat::Choice) {
        return format!("{{{{ frame.choice({path}) }}}}");
    }
    if matches!(field.kind, FieldType::Text | FieldType::Integer) && !field.optional {
        format!("{{{{ {path} }}}}")
    } else {
        format!("{{{{ frame.shown({path}) }}}}")
    }
}

/// Formulaire de recherche, absent si la ressource n'a ni texte, ni choix.
fn filter_form(resource: &Resource) -> String {
    if !search::has_form(resource) {
        return String::new();
    }
    let text = if search::has_text(resource) {
        "  {% call ui::recherche(form, frame.t(\"Texte à chercher\")) %}{% endcall %}\n"
    } else {
        ""
    };
    let filters = search::filters(resource).map(|field| {
        let (name, label) = (&field.name, field.label());
        let call = match field.kind {
            FieldType::Link | FieldType::Links => format!("choix(form, \"{name}\", frame.t(\"{label}\"), choices.{name}, requis=false, filtre=true)"),
            FieldType::Text => format!("liste_deroulante(form, \"{name}\", frame.t(\"{label}\"), {}, requis=false, filtre=true)", rules::list(&field.details.choices, '"')),
            _ => format!("oui_non(form, \"{name}\", frame.t(\"{label}\"), filtre=true)"),
        };
        format!("  {{% call ui::{call} %}}{{% endcall %}}\n")
    });
    let filters: String = filters.collect();
    let filters = if filters.is_empty() {
        filters
    } else {
        format!(
            "  <details class=\"volet\"{{% if list.is_narrowed() %}} open{{% endif %}}>\n    <summary>{{{{ frame.t(\"Filtres\") }}}}</summary>\n    <div class=\"volet-champs\">\n{filters}{{% call ui::bouton(frame.t(\"Appliquer\"), \"secondaire\") %}}{{% endcall %}}\n    </div>\n  </details>\n"
        )
    };
    format!(
        r#"{{% if !items.is_empty() || list.is_filtered() %}}
<form class="filtres" method="get" action="/{{{{module}}}}/pages/{{{{plural}}}}" role="search">
{text}{filters}  {{% if !form.value("sort").is_empty() %}}<input type="hidden" name="sort" value="{{{{ form.value("sort") }}}}">{{% endif %}}
</form>
{{% endif %}}
"#
    )
}

fn input(field: &Field) -> String {
    let (name, label) = (&field.name, field.label());
    let label = format!("frame.t(\"{label}\")");
    let suffix = if field.optional { ", requis=false" } else { "" };
    let call = match (field.kind, field.optional) {
        (FieldType::Boolean, false) => format!("case(form, \"{name}\", {label})"),
        (FieldType::Boolean, true) => format!("oui_non(form, \"{name}\", {label})"),
        (FieldType::Links, _) => format!("cases(form, \"{name}\", {label}, choices.{name})"),
        (FieldType::Link, _) => {
            format!("choix(form, \"{name}\", {label}, choices.{name}{suffix})")
        }
        _ => {
            let kind = field.input_type();
            let kind = kind.map_or_else(String::new, |kind| format!(", \"{kind}\""));
            let step = field.step();
            let step = step.map_or_else(String::new, |step| format!(", pas=\"{step}\""));
            let help = match field.help() {
                Some(help) => format!(", aide=frame.t(\"{}\")", help.filled()),
                None if field.kind == FieldType::Instant => {
                    ", aide=frame.t(frame.zone.help())".to_owned()
                }
                None => String::new(),
            };
            match field.details.format {
                TextFormat::Long => format!("zone(form, \"{name}\", {label}{help}{suffix})"),
                TextFormat::Choice => {
                    let choices = rules::list(&field.details.choices, '"');
                    format!("liste_deroulante(form, \"{name}\", {label}, {choices}{help}{suffix})")
                }
                _ => format!("champ(form, \"{name}\", {label}{kind}{help}{step}{suffix})"),
            }
        }
    };
    format!("  {{% call ui::{call} %}}{{% endcall %}}\n")
}

/// Une saisie refusée revient avec l'erreur du champ. Sans champ obligatoire, rien à refuser.
fn invalid_page(fields: &[Field]) -> String {
    let is_checked =
        |field: &&Field| !field.optional && field.kind != FieldType::Boolean && !field.is_many();
    let Some(field) = fields.iter().find(is_checked) else {
        return String::new();
    };
    let name = &field.name;
    format!(
        "\n#[tokio::test]\nasync fn reaffiche_une_saisie_refusee() {{\n    let mut app = App::start();\n{{{{sign_in}}}}    {{{{fields_start}}}}    let fields = {{{{FIELDS}}}}.iter().map(|(name, value)| {{\n        let is_emptied = *name == \"{name}\";\n        (*name, if is_emptied {{ \"\" }} else {{ *value }})\n    }});\n    let refused = app.submit(PAGES, &fields.collect::<Vec<_>>()).await;\n    assert_eq!(refused.status, 422);\n    assert!(refused.body.contains(\"id=\\\"{name}-erreur\\\"\"), \"{{}}\", refused.body);\n}}\n"
    )
}
