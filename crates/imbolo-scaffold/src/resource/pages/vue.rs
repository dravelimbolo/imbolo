//! Pages d'une ressource à la syntaxe de Vue.

use super::{
    Field, FieldType, Resource, Shape, TextFormat, VUE_GRID, VUE_TABLE, VUE_TILES, displayed,
    files, files_line, is_known, layout, rules, search, text,
};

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
    let listed = |line: &dyn Fn(&Field) -> String| {
        let columns = layout::columns(resource).into_iter();
        columns.map(line).collect()
    };
    let template = |name| format!("#[imbolo_template::vue(\"{{{{name}}}}/{name}.vue.html\")]");
    vec![
        ("{{use_template}}", String::new()),
        (
            "{{items}}",
            match layout::shape(resource) {
                Shape::Pictures => VUE_GRID,
                Shape::Tiles => VUE_TILES,
                Shape::Table => VUE_TABLE,
            }
            .to_owned(),
        ),
        ("{{template:liste}}", template("liste")),
        ("{{template:fiche}}", template("fiche")),
        ("{{template:formulaire}}", template("formulaire")),
        ("{{template:suppression}}", template("suppression")),
        (
            "{{form_fields}}",
            "    title: String,\n    action: String,\n".to_owned(),
        ),
        ("{{form_page}}", FORM_PAGE.to_owned()),
        (
            "{{headers}}",
            listed(&|f| {
                let (name, label) = (&f.name, text(f));
                if search::is_sortable(f) {
                    format!(
                        "            <th scope=\"col\" :aria-sort=\"list.direction('{name}')\"><a :href=\"list.sorted('{name}')\">{label}</a></th>\n"
                    )
                } else {
                    format!("            <th scope=\"col\">{label}</th>\n")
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
                format!(
                    "      <div>\n        <dt>{label}</dt>\n        <dd>{value}</dd>\n      </div>\n"
                )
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
            format!("            <th scope=\"row\"><a :href=\"'/{{{{module}}}}/pages/{{{{plural}}}}/' ~ item.id ~ '/fiche'\"><span class=\"dessin\"><Icone :nom=\"frame.resource_icon(ICON, TITLE)\" /></span>{value}</a></th>\n")
        } else {
            let icon = layout::value_icon(field);
            let icon = icon.map_or_else(String::new, |icon| format!("<Icone nom=\"{icon}\" />"));
            let label = if layout::needs_label(field) {
                format!(" :data-libelle=\"frame.t('{}')\"", field.label())
            } else {
                String::new()
            };
            format!("            <td{label}>{icon}{value}</td>\n")
        }
    });
    cells.collect()
}

fn picture(resource: &Resource) -> String {
    let file = resource.files.first();
    let line = |name: &str| {
        format!(
            "frame.image(item.{name}, '/api/v1/{{{{module}}}}/{{{{plural}}}}/' ~ item.id ~ '/fichiers/{name}')"
        )
    };
    file.map(|file| line(&file.name)).unwrap_or_default()
}

fn sheet_picture(resource: &Resource) -> String {
    if resource.files.is_empty() {
        return "      <span class=\"dessin\"><Icone :nom=\"{{item_icon}}\" /></span>\n".to_owned();
    }
    format!("      <Image :adresse=\"{}\" />\n", picture(resource))
}

fn sheet_texts(resource: &Resource) -> String {
    let texts = layout::long_texts(resource).map(|field| {
        let (is_known, value) = (is_known(field), displayed(field));
        format!("        <p v-if=\"{is_known}\" class=\"fiche-recit\">{value}</p>\n")
    });
    texts.collect()
}

fn sheet_details(resource: &Resource) -> String {
    let fields = layout::details(resource).map(|field| {
        let (label, value) = (text(field), displayed(field));
        format!("          <div><dt>{label}</dt><dd>{value}</dd></div>\n")
    });
    let files = files_line(
        resource,
        "          <div><dt>{label}</dt><dd><a :href=\"'/{{module}}/pages/{{plural}}/' ~ item.id ~ '/{name}'\">{{ frame.file(item.{name}) }}</a></dd></div>\n",
    );
    let lines: String = fields.chain([files]).collect();
    if lines.is_empty() {
        return lines;
    }
    format!("        <dl class=\"valeurs\">\n{lines}        </dl>\n")
}

fn filter_form(resource: &Resource) -> String {
    if !search::has_form(resource) {
        return String::new();
    }
    let text = if search::has_text(resource) {
        "      <Recherche :libelle=\"frame.t('Texte à chercher')\" />\n"
    } else {
        ""
    };
    let filters = search::filters(resource).map(|field| {
        let (name, label) = (&field.name, field.label());
        let (component, choices) = match field.kind {
            FieldType::Link | FieldType::Links => {
                ("Choix", format!(" :choix=\"choices.{name}\" facultatif"))
            }
            FieldType::Text => {
                let choices = rules::list(&field.details.choices, '\'');
                (
                    "ListeDeroulante",
                    format!(" :valeurs=\"{choices}\" facultatif"),
                )
            }
            _ => ("OuiNon", String::new()),
        };
        format!(
            "      <{component} nom=\"{name}\" :libelle=\"frame.t('{label}')\"{choices} filtre />\n"
        )
    });
    let filters: String = filters.collect();
    let filters = if filters.is_empty() {
        filters
    } else {
        format!(
            "      <details class=\"volet\" :open=\"list.is_narrowed()\">\n        <summary>{{{{ frame.t(\"Filtres\") }}}}</summary>\n        <div class=\"volet-champs\">\n{filters}      <Bouton genre=\"secondaire\">{{{{ frame.t(\"Appliquer\") }}}}</Bouton>\n        </div>\n      </details>\n"
        )
    };
    format!(
        r#"    <form v-if="!items.is_empty() || list.is_filtered()" class="filtres" method="get" action="/{{{{module}}}}/pages/{{{{plural}}}}" role="search">
{text}{filters}      <input v-if="!form.value('sort').is_empty()" type="hidden" name="sort" :value="form.value('sort')">
    </form>
"#
    )
}

fn input(field: &Field) -> String {
    let (name, label) = (&field.name, field.label());
    let suffix = if field.optional { " facultatif" } else { "" };
    let (component, suffix) = match (field.kind, field.optional) {
        (FieldType::Boolean, false) => ("Case", String::new()),
        (FieldType::Boolean, true) => ("OuiNon", String::new()),
        (FieldType::Links, _) => ("Cases", format!(" :choix=\"choices.{name}\"")),
        (FieldType::Link, _) => ("Choix", format!(" :choix=\"choices.{name}\"{suffix}")),
        _ => {
            let kind = field.input_type();
            let kind = kind.map_or_else(String::new, |kind| format!(" type=\"{kind}\""));
            let step = field.step();
            let step = step.map_or_else(String::new, |step| format!(" step=\"{step}\""));
            let help = match field.help() {
                Some(help) => format!(" :aide=\"frame.t('{}')\"", help.filled()),
                None if field.kind == FieldType::Instant => {
                    " :aide=\"frame.t(frame.zone.help())\"".to_owned()
                }
                None => String::new(),
            };
            match field.details.format {
                TextFormat::Long => ("Zone", format!("{help}{suffix}")),
                TextFormat::Choice => {
                    let choices = rules::list(&field.details.choices, '\'');
                    (
                        "ListeDeroulante",
                        format!(" :valeurs=\"{choices}\"{help}{suffix}"),
                    )
                }
                _ => ("Champ", format!("{kind}{step}{help}{suffix}")),
            }
        }
    };
    format!("      <{component} nom=\"{name}\" :libelle=\"frame.t('{label}')\"{suffix} />\n")
}
