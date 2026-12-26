//! Pages d'une ressource à la syntaxe d'Askama.

use super::{
    Field, FieldType, GRID, Resource, Shape, TABLE, TILES, TextFormat, displayed, files,
    files_line, is_known, layout, rules, search, text,
};

/// Gabarit de chaque page et valeurs qu'il affiche, avec Askama.
pub(super) fn values(resource: &Resource) -> Vec<(&'static str, String)> {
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
            match layout::shape(resource) {
                Shape::Pictures => GRID,
                Shape::Tiles => TILES,
                Shape::Table => TABLE,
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
            format!("      <th scope=\"row\"><a href=\"/{{{{module}}}}/pages/{{{{plural}}}}/{{{{ item.id }}}}/fiche\"><span class=\"dessin\">{{% call ui::icone(frame.resource_icon(ICON, TITLE)) %}}{{% endcall %}}</span>{value}</a></th>\n")
        } else {
            let icon = layout::value_icon(field).map_or_else(String::new, |icon| {
                format!("{{% call ui::icone(\"{icon}\") %}}{{% endcall %}}")
            });
            let label = if layout::needs_label(field) {
                format!(" data-libelle=\"{}\"", text(field))
            } else {
                String::new()
            };
            format!("      <td{label}>{icon}{value}</td>\n")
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
        return "  <span class=\"dessin\">{% call ui::icone({{item_icon}}) %}{% endcall %}</span>\n"
            .to_owned();
    }
    format!(
        "  {{% call ui::image({}) %}}{{% endcall %}}\n",
        picture(resource)
    )
}

fn sheet_texts(resource: &Resource) -> String {
    let texts = layout::long_texts(resource);
    let texts = texts.map(|field| {
        let is_known = is_known(field);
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
