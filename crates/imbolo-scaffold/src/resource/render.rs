//! Remplissage des modèles.

use imbolo_manifest::{CodeStyle, Database};

use super::{
    Field, FieldType, Resource, documents, existing, files, journal, labels, links, pages, rules,
    search, unique,
};

macro_rules! template {
    ($name:literal) => {
        include_str!(concat!("../../templates/resource/", $name, ".txt"))
    };
}

pub(super) const CARGO: &str = template!("Cargo.toml");
pub(super) const LIBRARY: &str = template!("lib.rs");
pub(super) const MODEL: &str = template!("model.rs");
pub(super) const SERVICE: &str = template!("service.rs");
const TABLE: &str = template!("storage.rs");
const DOCUMENTS: &str = template!("documents.rs");
const PORT: &str = template!("port.rs");
pub(super) const HTTP: &str = template!("http.rs");
pub(super) const TEST: &str = template!("test.rs");

/// Modèle de stockage, selon la base du module.
pub(super) const fn storage(database: Database) -> &'static str {
    match database {
        Database::Mongodb => DOCUMENTS,
        Database::Sqlite | Database::Postgres | Database::Mysql => TABLE,
    }
}

/// Remplit un modèle. `date` préfixe le nom de la migration.
pub(super) fn render(template: &str, resource: &Resource, style: CodeStyle, date: &str) -> String {
    let values = values(resource, style, date).into_iter();
    values.fold(template.to_owned(), |text, (from, to)| {
        text.replace(from, &to)
    })
}

fn values(resource: &Resource, style: CodeStyle, date: &str) -> Vec<(&'static str, String)> {
    // Ces valeurs figurent aussi dans celles qui précèdent.
    let names = [
        ("{{model}}", path(style.layout().model)),
        ("{{date}}", date.to_owned()),
        ("{{title}}", resource.title()),
        ("{{label}}", resource.label()),
        ("{{labels}}", labels::resource_comment(resource)),
        ("{{module}}", resource.module.clone()),
        ("{{plural}}", resource.plural.clone()),
        ("{{name}}", resource.snake_name()),
        ("{{Name}}", resource.name.clone()),
    ];
    let values = organisation(style)
        .into_iter()
        .chain(field_lines(&resource.fields))
        .chain(field_tests(resource))
        .chain(documents::values(resource))
        .chain(files::values(resource))
        .chain(journal::values(resource))
        .chain(search::values(resource))
        .chain(pages::common(resource))
        .chain([unique::tests(resource)])
        .chain(links::values(resource))
        .chain([pages::start(resource)])
        .chain(unique::values(resource))
        .chain(access(resource))
        .chain(names);
    values.collect()
}

/// Chemin Rust d'un dossier du module.
pub(super) fn path(directory: &str) -> String {
    format!("crate::{}", directory.replace('/', "::"))
}

/// Seuls les chemins et la place du trait du repository dépendent de l'organisation.
fn organisation(style: CodeStyle) -> Vec<(&'static str, String)> {
    const ASYNC_TRAIT: &str = "use async_trait::async_trait;\n";
    let layout = style.layout();
    let (model, service, storage) = (
        path(layout.model),
        path(layout.service),
        path(layout.storage),
    );
    let import = |path: &str| format!("use {path}::{{{{name}}}}::{{{{Name}}}}Repository;\n");
    let port = format!("{PORT}\n");
    let mut directories: Vec<_> = [layout.model, layout.service, layout.storage, layout.http]
        .iter()
        .filter_map(|directory| directory.split('/').next())
        .chain(["resources"])
        .collect();
    directories.sort_unstable();
    directories.dedup();
    let modules = directories.iter().map(|name| format!("mod {name};\n"));
    let mut values = vec![("{{modules}}", modules.collect())];
    let [in_service, imported, in_storage, exported, attribute] = match style {
        CodeStyle::Hexagonal => {
            let exported = import(&service);
            [
                port,
                String::new(),
                String::new(),
                exported,
                ASYNC_TRAIT.to_owned(),
            ]
        }
        CodeStyle::NTiers => {
            let imported = format!("\n{}", import(&storage).trim_end());
            [String::new(), imported, port, String::new(), String::new()]
        }
    };
    values.extend([
        ("{{service_port}}", in_service),
        ("{{port_import}}", imported),
        ("{{storage_port}}", in_storage),
        ("{{storage_port_import}}", exported),
        ("{{service_imports}}", attribute),
        ("{{model}}", model),
        ("{{service}}", service),
    ]);
    values
}

const PUBLIC_START: &str = "    let app = App::start();\n";
const PROTECTED_START: &str =
    "    let mut app = App::start();\n    app.login_as_administrator().await;\n";
const ACCESS_TEST: &str = r#"
#[tokio::test]
async fn protege_les_donnees() {
    let mut app = App::start();
    assert_eq!(app.get(PATH).await.0, 401);
    assert_eq!(app.post(PATH, json!({})).await.0, 401);

    app.login_as_member(&[]).await;
    assert_eq!(app.get(PATH).await.0, 403);
    app.login_as_member(&["{{module}}.{{plural}}.voir"]).await;
    assert_eq!(app.get(PATH).await.0, 200);
{{choices_access}}    let url = format!("{PATH}/{}", i64::MAX);
    assert_eq!(app.post(PATH, json!({})).await.0, 403);
    assert_eq!(app.put(&url, json!({})).await.0, 403);
    assert_eq!(app.delete(&url).await.0, 403);
    // Chaque droit s'accorde séparément.
    app.login_as_member(&["{{module}}.{{plural}}.supprimer"]).await;
    assert_eq!(app.delete(&url).await.0, 404);
    assert_eq!(app.put(&url, json!({})).await.0, 403);
}
"#;

const JOURNAL_TEST: &str = r#"
#[tokio::test]
async fn garde_une_ligne_par_action_reussie() {
    let mut app = App::start();
    app.login_as_administrator().await;
    let body = {{call_body}};
    let id = app.post(PATH, body.clone()).await.1["id"].clone();
    let url = format!("{PATH}/{id}");
    // Enregistrer la même valeur n'est pas un changement, et un refus ne laisse rien.
    assert_eq!(app.put(&url, body.clone()).await.0, 200);
    assert_eq!(app.delete(&url).await.0, 204);
    assert_eq!(app.put(&url, body).await.0, 404);
    let journal = "/api/v1/auth/journal?resource={{module}}.{{plural}}&element=";
    let (status, entries) = app.get(&format!("{journal}{id}&size=2")).await;
    assert_eq!(status, 200, "{entries}");
    let actions = [&entries[0]["action"], &entries[1]["action"]];
    assert_eq!(actions, [&json!("suppression"), &json!("ajout")]);
}
"#;

/// Règles d'accès et tests correspondants.
fn access(resource: &Resource) -> [(&'static str, String); 6] {
    let link = resource.fields.iter().find(|field| field.target.is_some());
    let choices = link.map(|field| {
        format!(
            "    // Les choix servent aussi à filtrer la liste.\n    assert_eq!(app.get(&format!(\"{{PATH}}/choix/{}\")).await.0, 200);\n",
            field.name
        )
    });
    let choices = choices.unwrap_or_default();
    let (start, test) = if resource.is_public {
        (PUBLIC_START, "")
    } else {
        (PROTECTED_START, ACCESS_TEST)
    };
    let rule = |action: &str| {
        if resource.is_public {
            return "Access::Public".to_owned();
        }
        format!("Access::Permission(\"{}.{action}\")", resource.scope())
    };
    [
        ("{{read}}", rule("voir")),
        ("{{create}}", rule("ajouter")),
        ("{{update}}", rule("modifier")),
        ("{{delete}}", rule("supprimer")),
        ("{{start}}", start.to_owned()),
        (
            "{{access_test}}",
            test.replace("{{choices_access}}", &choices),
        ),
    ]
}

/// Une ligne par champ, selon l'endroit du modèle.
fn field_lines(fields: &[Field]) -> Vec<(&'static str, String)> {
    let each = |line: &dyn Fn(&Field) -> String| fields.iter().map(line).collect::<String>();
    let columns = |line: &dyn Fn(&Field) -> String| {
        let fields = fields.iter().filter(|field| !field.is_many());
        fields.map(line).collect::<String>()
    };
    let copy = |from: &str| each(&|f| format!("{0}: {from}.{0},\n", f.name));
    vec![
        ("{{validation}}", rules::validation(fields)),
        ("{{field_choices}}", rules::choices(fields)),
        (
            "{{fields}}",
            each(&|f| format!("pub {}: {},\n", f.name, f.rust_type())),
        ),
        (
            "{{private_fields}}",
            each(&|f| {
                let link = f.target.as_ref();
                let start = if f.is_many() {
                    existing::LINKS
                } else {
                    existing::LINK
                };
                let link = link.map(|target| format!("/// {start}{}.\n", target.name));
                let (link, schema) = (link.unwrap_or_default(), f.schema());
                let texts = labels::field_comment(f.label.as_ref(), f.details.hint.as_ref());
                format!("{link}{schema}{texts}{}: {},\n", f.name, f.rust_type())
            }),
        ),
        (
            "{{row_fields}}",
            columns(&|f| format!("pub {}: {},\n", f.name, f.row_type())),
        ),
        (
            "{{from_row}}",
            each(&|f| {
                if f.is_many() {
                    return format!("{}: Vec::new(),\n", f.name);
                }
                format!("{0}: row.{0}{1},\n", f.name, f.conversion())
            }),
        ),
        ("{{from_content}}", copy("content")),
        ("{{from_request}}", copy("request")),
        (
            "{{to_row}}",
            columns(&|f| format!("{0}: Set(content.{0}{1}),\n", f.name, f.conversion())),
        ),
        (
            "{{columns}}",
            columns(&|f| format!(".col({})\n", f.column())),
        ),
        (
            "{{sample}}",
            each(&|f| format!("{}: {},\n", f.name, f.rust_sample())),
        ),
    ]
}

/// Valeurs et cas d'erreur des tests.
fn field_tests(resource: &Resource) -> Vec<(&'static str, String)> {
    let fields = &resource.fields;
    let is_text = |field: &&Field| field.kind == FieldType::Text;
    let required_text = fields.iter().filter(is_text).find(|field| !field.optional);
    let status = if fields.iter().all(|field| field.optional) {
        "201"
    } else {
        "422"
    };
    let unit = required_text.map(|field| invalid_test(resource, field));
    let http = required_text.map(invalid_http);
    vec![
        ("{{empty_status}}", status.to_owned()),
        ("{{invalid_test}}", unit.unwrap_or_default()),
        ("{{invalid_http}}", http.unwrap_or_default()),
        (
            "{{journal_test}}",
            // Une adresse publique ne connaît pas la personne : rien n'est noté.
            if resource.is_public { "" } else { JOURNAL_TEST }.to_owned(),
        ),
    ]
}

fn invalid_test(resource: &Resource, field: &Field) -> String {
    let (name, length, field) = (&resource.name, field.details.length() + 1, &field.name);
    format!(
        "\n#[tokio::test]\nasync fn refuse_un_contenu_invalide() {{\nlet service = {name}Service::new(Arc::new(Mock{name}Repository::default()));\nfor text in [\" \".to_owned(), \"x\".repeat({length})] {{\nlet mut content = content();\ncontent.{field} = text;\nlet error = service.create(content).await.unwrap_err();\nassert_eq!(error.kind, ErrorKind::Invalid);\nassert!(error.fields.contains_key(\"{field}\"));\n}}\n}}\n"
    )
}

fn invalid_http(field: &Field) -> String {
    format!(
        "let mut empty = {{{{call_body}}}};\nempty[\"{0}\"] = json!(\" \");\nlet (status, error) = app.post(PATH, empty).await;\nassert_eq!((status, &error[\"fields\"][\"{0}\"]), (422, &json!(\"est obligatoire\")));\n",
        field.name
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Le premier repère remplacé gagne : un second du même nom afficherait la mauvaise valeur.
    #[test]
    fn chaque_repere_a_une_seule_valeur() {
        let field = |text: &str| {
            text.parse::<Field>()
                .unwrap_or_else(|error| panic!("{error}"))
        };
        let resource = Resource {
            name: "Produit".to_owned(),
            plural: "produits".to_owned(),
            module: "catalogue".to_owned(),
            database: Database::Sqlite,
            is_public: false,
            fields: ["nom:text", "prix:decimal"].map(field).to_vec(),
            files: Vec::new(),
            labels: labels::Labels::default(),
        };
        let mut seen = std::collections::BTreeMap::new();
        for (name, value) in values(&resource, CodeStyle::Hexagonal, "m1") {
            let known = seen.insert(name, value.clone());
            assert!(known.is_none_or(|known| known == value), "{name}");
        }
    }
}
