//! Pages d'une ressource à la syntaxe de Vue.

use super::{Field, FieldType, Resource, displayed, files, files_line, search, text};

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
    let template = |name| format!("#[imbolo_template::vue(\"{{{{name}}}}/{name}.vue.html\")]");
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
            each(&|f| {
                let (name, label) = (&f.name, text(f));
                if search::is_sortable(f) {
                    format!(
                        "          <th scope=\"col\" :aria-sort=\"list.direction('{name}')\"><a :href=\"list.sorted('{name}')\">{label}</a></th>\n"
                    )
                } else {
                    format!("          <th scope=\"col\">{label}</th>\n")
                }
            }),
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
        ("{{filter_form}}", filter_form(resource)),
        files::page(resource, &template("fichier")),
        (
            "{{file_headers}}",
            files_line(resource, "          <th scope=\"col\">{label}</th>\n"),
        ),
        (
            "{{file_cells}}",
            files_line(
                resource,
                "          <td><a :href=\"'/{{module}}/pages/{{plural}}/' ~ item.id ~ '/{name}'\">{{ frame.file(item.{name}) }}</a></td>\n",
            ),
        ),
    ]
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
            FieldType::Link => ("Choix", format!(" :choix=\"choices.{name}\" facultatif")),
            _ => ("OuiNon", String::new()),
        };
        format!(
            "      <{component} nom=\"{name}\" :libelle=\"frame.t('{label}')\"{choices} filtre />\n"
        )
    });
    let filters: String = filters.collect();
    format!(
        r#"    <form v-if="!items.is_empty() || list.is_filtered()" class="filtres" method="get" action="/{{{{module}}}}/pages/{{{{plural}}}}" role="search">
{text}{filters}      <input v-if="!form.value('sort').is_empty()" type="hidden" name="sort" :value="form.value('sort')">
      <Bouton genre="secondaire">{{{{ frame.t("Rechercher") }}}}</Bouton>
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
