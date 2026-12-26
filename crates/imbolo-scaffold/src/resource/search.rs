//! Recherche, ordre et filtres d'une liste, selon les champs de la ressource.

use super::links::{self, pascal};
use super::{Field, FieldType, Resource, TextFormat};

/// Paramètres déjà pris par la liste et par le message d'une action terminée.
const RESERVED: [&str; 5] = ["page", "size", "search", "sort", "avis"];

/// Textes où chercher. Une couleur ou un choix ne se cherche pas mot à mot.
pub(super) fn texts(resource: &Resource) -> Vec<&Field> {
    let is_searched = |field: &&Field| {
        let format = field.details.format;
        field.kind == FieldType::Text && !matches!(format, TextFormat::Color | TextFormat::Choice)
    };
    resource.fields.iter().filter(is_searched).collect()
}

/// Colonnes proposées à la liste, en plus de l'identifiant. L'ordre d'un lien n'a pas de sens :
/// la base ne connaît que son identifiant.
pub(super) fn sorts(resource: &Resource) -> Vec<&Field> {
    let fields = resource.fields.iter();
    fields.filter(|field| is_sortable(field)).collect()
}

pub(super) fn is_sortable(field: &Field) -> bool {
    field.target.is_none() && field.is_listed()
}

/// Champs qui n'ont que quelques valeurs. Un nom réservé reste un champ sans filtre.
pub(super) fn filters(resource: &Resource) -> impl Iterator<Item = &Field> {
    resource.fields.iter().filter(|field| {
        let is_choice = field.is_format(TextFormat::Choice);
        (is_choice || field.kind == FieldType::Boolean || field.target.is_some())
            && !RESERVED.contains(&field.name.as_str())
    })
}

pub(super) fn has_text(resource: &Resource) -> bool {
    !texts(resource).is_empty()
}

/// Indique si la liste a un formulaire de recherche.
pub(super) fn has_form(resource: &Resource) -> bool {
    has_text(resource) || filters(resource).next().is_some()
}

fn has_linked_filter(resource: &Resource) -> bool {
    filters(resource).any(|field| field.target.is_some())
}

fn each(resource: &Resource, line: impl Fn(&Field) -> String) -> String {
    filters(resource).map(line).collect()
}

fn when(condition: bool, text: &str) -> String {
    if condition { text } else { "" }.to_owned()
}

/// Énumère des noms de champs, entourés d'accents graves.
fn quoted(fields: &[&Field]) -> String {
    let names = fields.iter().map(|field| format!("`{}`", field.name));
    names.collect::<Vec<_>>().join(", ")
}

/// Valeurs de tous les modèles. Elles contiennent des noms à remplir ensuite.
pub(super) fn values(resource: &Resource) -> Vec<(&'static str, String)> {
    let mut values = vec![("{{search_model}}", model(resource))];
    values.extend(storage(resource));
    values.extend(http(resource));
    values.extend(pages(resource));
    values.push(("{{search_test}}", http_test(resource)));
    values.push(("{{search_page_test}}", page_test(resource)));
    values
}

fn model(resource: &Resource) -> String {
    let texts = texts(resource);
    let search = format!(
        "    /// Texte contenu dans {}.\n    pub search: String,\n",
        quoted(&texts)
    );
    let search = when(!texts.is_empty(), &search);
    let filters = each(resource, |field| {
        format!("pub {}: Option<{}>,\n", field.name, value_type(field))
    });
    let sorts = sorts(resource);
    let variants: String = sorts
        .iter()
        .map(|field| format!("{},\n", pascal(&field.name)))
        .collect();
    let names: String = sorts
        .iter()
        .map(|field| format!("(\"{}\", Self::{}),\n", field.name, pascal(&field.name)))
        .collect();
    let count = sorts.len() + 1;
    format!(
        "
/// Critères d'une liste. Une valeur absente ne réduit rien.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct {{{{Name}}}}Search {{
{search}    /// Sans ordre demandé, les éléments suivent celui de leur création.
    pub sort: Option<imbolo_runtime::input::Order<{{{{Name}}}}Sort>>,
{filters}}}

/// Colonnes qui peuvent ordonner une liste.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum {{{{Name}}}}Sort {{
Id,
{variants}}}

impl {{{{Name}}}}Sort {{
    /// Nom de chaque colonne dans une adresse.
    pub const ALL: [(&'static str, Self); {count}] = [(\"id\", Self::Id),
{names}];
}}
"
    )
}

const fn value_type(field: &Field) -> &'static str {
    match field.kind {
        FieldType::Text => "String",
        FieldType::Boolean => "bool",
        _ => "i64",
    }
}

fn storage(resource: &Resource) -> Vec<(&'static str, String)> {
    let columns = texts(resource).into_iter();
    let columns: Vec<_> = columns
        .map(|field| format!("Column::{}", pascal(&field.name)))
        .collect();
    let start = if columns.is_empty() {
        "Entity::find()".to_owned()
    } else {
        let columns = columns.join(", ");
        format!("imbolo_data::search::containing(Entity::find(), &search.search, [{columns}])")
    };
    let filters = each(resource, |field| {
        if field.is_many() {
            return format!(
                "\n.apply_if(search.{}, |query, value| query.filter(Column::Id.in_subquery({}.items(value))))",
                field.name,
                links::join_constant(field)
            );
        }
        format!(
            "\n.apply_if(search.{}{}, |query, value| query.filter(Column::{}.eq(value)))",
            field.name,
            if field.kind == FieldType::Text {
                ".as_deref()"
            } else {
                ""
            },
            pascal(&field.name)
        )
    });
    let function = format!(
        "/// Éléments qui répondent aux critères.\nfn matching(search: &{{{{Name}}}}Search) -> sea_orm::Select<Entity> {{\n    {start}{filters}\n}}\n\n"
    );
    let has_form = has_form(resource);
    let [matching, counted] = if has_form {
        ["matching(search)", "search"]
    } else {
        ["Entity::find()", "_search"]
    };
    let sorts = sorts(resource).into_iter();
    let sorts = sorts.map(|field| {
        let name = pascal(&field.name);
        format!("{{{{Name}}}}Sort::{name} => Column::{name},\n")
    });
    vec![
        ("{{matching_function}}", when(has_form, &function)),
        ("{{matching}}", matching.to_owned()),
        ("{{counted_search}}", counted.to_owned()),
        ("{{sort_columns}}", sorts.collect()),
        (
            "{{query_trait}}",
            when(filters_exist(resource), "QueryTrait, "),
        ),
    ]
}

fn filters_exist(resource: &Resource) -> bool {
    filters(resource).next().is_some()
}

fn http(resource: &Resource) -> Vec<(&'static str, String)> {
    let texts = texts(resource);
    let search = format!(
        "    /// Texte cherché dans {}, sans tenir compte des majuscules.\n    #[serde(default)]\n    search: String,\n",
        quoted(&texts)
    );
    let members = each(resource, |field| {
        format!(
            "    /// Garde seulement les éléments qui ont cette valeur.\n    {}: Option<{}>,\n",
            field.name,
            value_type(field)
        )
    });
    let has_links = resource.fields.iter().any(|field| field.target.is_some());
    vec![
        ("{{search_parameter}}", when(!texts.is_empty(), &search)),
        (
            "{{sort_order}}",
            format!(
                "`id`{}",
                sorts(resource)
                    .iter()
                    .map(|field| format!(", `{}`", field.name))
                    .collect::<String>()
            ),
        ),
        ("{{filter_parameters}}", members),
        (
            "{{search_value}}",
            when(!texts.is_empty(), "search: self.search,\n"),
        ),
        (
            "{{filter_values}}",
            each(resource, |field| format!("{0}: self.{0},\n", field.name)),
        ),
        ("{{query_import}}", when(has_links, ", Query")),
    ]
}

fn pages(resource: &Resource) -> Vec<(&'static str, String)> {
    let search = has_text(resource).then_some("search");
    let names = filters(resource).map(|field| field.name.as_str());
    let names = search.into_iter().chain(names);
    let names: Vec<_> = names.map(|name| format!("\"{name}\"")).collect();
    let has_form = has_form(resource);
    let has_choices = has_linked_filter(resource);
    vec![
        ("{{filter_names}}", names.join(", ")),
        (
            "{{list_members}}",
            when(has_form, "    form: FormState,\n")
                + &when(has_choices, "    choices: Choices,\n"),
        ),
        (
            "{{list_values}}",
            when(has_form, "form, ") + &when(has_choices, "choices, "),
        ),
        (
            "{{list_form}}",
            if has_form { "form.clone()" } else { "form" }.to_owned(),
        ),
        (
            "{{list_choices}}",
            when(
                has_choices,
                "    let choices = Choices::read(&service, &form).await?;\n",
            ),
        ),
    ]
}

/// Paramètres auxquels répond la valeur d'exemple.
fn matching_query(resource: &Resource) -> String {
    let search = match searched(resource) {
        Some(field) if is_known(field) => format!("&search={}", swapped(&field.json_sample())),
        Some(_) => "&search={search}".to_owned(),
        None => String::new(),
    };
    let filters = each(resource, |field| match field.kind {
        FieldType::Boolean => format!("&{}=true", field.name),
        FieldType::Text => format!("&{}={}", field.name, field.form_sample()),
        _ => format!("&{0}={{{0}}}", field.name),
    });
    format!("{search}{filters}")
}

/// Texte dont la valeur d'exemple sert à chercher : un texte simple si possible.
fn searched(resource: &Resource) -> Option<&Field> {
    let texts = texts(resource);
    let known = texts.iter().copied().find(|field| is_known(field));
    known.or_else(|| texts.first().copied())
}

/// Vrai si la valeur d'exemple est fixe et se place telle quelle dans une adresse.
fn is_known(field: &Field) -> bool {
    matches!(
        field.details.format,
        TextFormat::Plain | TextFormat::Long | TextFormat::Slug
    ) && !field.details.is_unique
}

/// `"Exemple"` devient `eXEMPLE` : la recherche ignore les majuscules.
fn swapped(sample: &str) -> String {
    let letters = sample.trim_matches('"').chars();
    let letters = letters.map(|letter| {
        if letter.is_ascii_uppercase() {
            letter.to_ascii_lowercase()
        } else {
            letter.to_ascii_uppercase()
        }
    });
    letters.collect()
}

/// Lit le texte à chercher dans l'élément créé, si sa valeur change à chaque test.
fn read_search(resource: &Resource) -> String {
    let read = searched(resource).filter(|field| !is_known(field));
    let read = read.map(|field| {
        format!(
            "    let search = body[\"{}\"].as_str().unwrap().trim_start_matches(['+', '#']);\n",
            field.name
        )
    });
    read.unwrap_or_default()
}

fn http_test(resource: &Resource) -> String {
    let matching = format!("\"size=100{}\"", matching_query(resource));
    let read = read_search(resource);
    let matching = if has_linked_filter(resource) || !read.is_empty() {
        format!("&format!({matching})")
    } else {
        matching
    };
    let linked = filters(resource).filter(|field| field.target.is_some());
    let linked = linked.map(|field| {
        let first = if field.is_many() { "[0]" } else { "" };
        format!("    let {0} = &body[\"{0}\"]{first};\n", field.name)
    });
    let linked: String = linked.collect();
    let mut excluded = Vec::new();
    if has_text(resource) {
        excluded.push("search=exem%25".to_owned());
    }
    excluded.extend(filters(resource).map(|field| match field.kind {
        FieldType::Boolean => format!("{}=false", field.name),
        FieldType::Text => format!("{}=inconnu", field.name),
        _ => format!("{}=0", field.name),
    }));
    let blank: String = excluded
        .iter()
        .filter_map(|text| text.split_once('='))
        .map(|(name, _)| format!("&{name}="))
        .collect();
    let excluded: String = excluded
        .iter()
        .map(|text| format!("    assert!(!found(\"{text}\").await);\n"))
        .collect();
    let sorts: String = sorts(resource)
        .iter()
        .map(|field| format!(", \"{0}\", \"-{0}\"", field.name))
        .collect();
    format!(
        r#"
#[tokio::test]
async fn cherche_trie_et_filtre() {{
{{{{start}}}}    let body = {{{{call_body}}}};
    let (_, created) = app.post(PATH, body.clone()).await;
{read}{linked}    let found = async |criteria: &str| {{
        let (status, list) = app.get(&format!("{{PATH}}?sort=-id&{{criteria}}")).await;
        assert_eq!(status, 200, "{{list}}");
        let mut items = list.as_array().unwrap().iter();
        items.any(|item| item["id"] == created["id"])
    }};
    // Un champ laissé vide par un formulaire ne réduit rien.
    assert!(found("page={blank}").await);
    assert!(found({matching}).await);
{excluded}    for order in ["id", "-id"{sorts}] {{
        assert_eq!(app.get(&format!("{{PATH}}?sort={{order}}")).await.0, 200);
    }}
    let (status, error) = app.get(&format!("{{PATH}}?sort=inconnu")).await;
    assert_eq!((status, &error["fields"]["sort"]), (422, &json!("ordre inconnu")));
}}
"#
    )
}

fn page_test(resource: &Resource) -> String {
    // Sans connexion, l'application du test ne change pas.
    let variable = if resource.is_public { "app" } else { "mut app" };
    let test = when(
        has_text(resource),
        r#"
#[tokio::test]
async fn garde_la_recherche_dans_la_page() {
    let {{app}} = App::start();
{{sign_in}}    let list = app.page(&format!("{PAGES}?search=%22%3E%26+x&sort=-id")).await;
    assert_eq!(list.status, 200);
    assert!(list.body.contains("Aucun résultat"));
    assert!(list.body.contains("value=\"&#34;&#62;&#38; x\""), "{}", list.body);
}
"#,
    );
    test.replace("{{app}}", variable)
}
