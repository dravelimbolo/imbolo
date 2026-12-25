//! Remplissage des modèles.

use imbolo_manifest::CodeStyle;

use super::{Field, FieldType, Resource, existing, files, labels, links, pages, search};

macro_rules! template {
    ($name:literal) => {
        include_str!(concat!("../../templates/resource/", $name, ".txt"))
    };
}

pub(super) const CARGO: &str = template!("Cargo.toml");
pub(super) const LIBRARY: &str = template!("lib.rs");
pub(super) const MODEL: &str = template!("model.rs");
pub(super) const SERVICE: &str = template!("service.rs");
pub(super) const STORAGE: &str = template!("storage.rs");
const PORT: &str = template!("port.rs");
pub(super) const HTTP: &str = template!("http.rs");
pub(super) const TEST: &str = template!("test.rs");

const TEXT_LIMIT: &str = "\n/// Longueur maximale d'un texte, identique sur toutes les bases.\nconst MAXIMUM_TEXT_LENGTH: usize = 255;\n";

/// Remplit un modèle. `date` préfixe le nom de la migration.
pub(super) fn render(template: &str, resource: &Resource, style: CodeStyle, date: &str) -> String {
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
    let replacements = organisation(style)
        .into_iter()
        .chain(field_lines(&resource.fields))
        .chain(field_tests(resource))
        .chain(files::values(resource))
        .chain(search::values(resource))
        .chain(pages::common(resource))
        .chain(links::values(resource))
        .chain(access(resource))
        .chain(names);
    replacements.fold(template.to_owned(), |text, (from, to)| {
        text.replace(from, &to)
    })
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

    let (email, password) = (App::unique_email(), "une phrase assez longue");
    app.register(&email, password).await;
    assert_eq!(app.login(&email, password).await, 200);
    assert_eq!(app.get(PATH).await.0, 200);
{{choices_access}}    assert_eq!(app.post(PATH, json!({})).await.0, 403);
}
"#;

/// Règles d'accès et tests correspondants.
fn access(resource: &Resource) -> [(&'static str, String); 4] {
    let link = resource.fields.iter().find(|field| field.target.is_some());
    let choices = link.map(|field| {
        format!(
            "    // Les choix servent aussi à filtrer la liste.\n    assert_eq!(app.get(&format!(\"{{PATH}}/choix/{}\")).await.0, 200);\n",
            field.name
        )
    });
    let choices = choices.unwrap_or_default();
    let [read, write, start, test] = if resource.is_public {
        ["Access::Public", "Access::Public", PUBLIC_START, ""]
    } else {
        [
            "Access::Authenticated",
            "Access::Role(\"admin\")",
            PROTECTED_START,
            ACCESS_TEST,
        ]
    };
    [
        ("{{read}}", read.to_owned()),
        ("{{write}}", write.to_owned()),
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
    let copy = |from: &str| each(&|f| format!("{0}: {from}.{0},\n", f.name));
    vec![
        ("{{validation}}", validation(fields)),
        (
            "{{fields}}",
            each(&|f| format!("pub {}: {},\n", f.name, f.rust_type())),
        ),
        (
            "{{private_fields}}",
            each(&|f| {
                // Écrit sur place dans la documentation, comme un texte.
                let inline = match &f.target {
                    Some(target) => format!("/// {}{}.\n", existing::LINK, target.name),
                    None if f.kind.is_time() => "#[schema(inline)]\n".to_owned(),
                    None => String::new(),
                };
                let label = labels::field_comment(f.label.as_ref());
                format!("{inline}{label}{}: {},\n", f.name, f.rust_type())
            }),
        ),
        (
            "{{row_fields}}",
            each(&|f| format!("pub {}: {},\n", f.name, f.row_type())),
        ),
        (
            "{{from_row}}",
            each(&|f| format!("{0}: row.{0}{1},\n", f.name, f.conversion())),
        ),
        ("{{from_content}}", copy("content")),
        ("{{from_request}}", copy("request")),
        (
            "{{to_row}}",
            each(&|f| format!("{0}: Set(content.{0}{1}),\n", f.name, f.conversion())),
        ),
        ("{{columns}}", each(&|f| format!(".col({})\n", f.column()))),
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
    let text_limit = fields.iter().find(is_text).map_or("", |_| TEXT_LIMIT);
    let status = if fields.iter().all(|field| field.optional) {
        "201"
    } else {
        "422"
    };
    let unit = required_text.map(|field| invalid_test(resource, field));
    let http = required_text.map(invalid_http);
    vec![
        ("{{text_limit}}", text_limit.to_owned()),
        ("{{empty_status}}", status.to_owned()),
        ("{{invalid_test}}", unit.unwrap_or_default()),
        ("{{invalid_http}}", http.unwrap_or_default()),
    ]
}

/// Contrôles de tous les champs, réunis dans une seule liste d'erreurs.
fn validation(fields: &[Field]) -> String {
    let texts = fields.iter().filter(|field| field.kind == FieldType::Text);
    let checks: String = texts.map(text_validation).collect();
    if checks.is_empty() {
        return "Vec::new()\n".to_owned();
    }
    format!("let mut errors = Vec::new();\n{checks}errors\n")
}

fn text_validation(field: &Field) -> String {
    let name = &field.name;
    let length = "chars().count() > MAXIMUM_TEXT_LENGTH";
    let too_long = format!(
        "errors.push((\"{name}\", format!(\"{{MAXIMUM_TEXT_LENGTH}} caractères au maximum\")));"
    );
    if field.optional {
        return format!(
            "if self.{name}.as_ref().is_some_and(|text| text.{length}) {{ {too_long} }}\n"
        );
    }
    format!(
        "if self.{name}.trim().is_empty() {{ errors.push((\"{name}\", \"est obligatoire\".to_owned())); }}\nif self.{name}.{length} {{ {too_long} }}\n"
    )
}

fn invalid_test(resource: &Resource, field: &Field) -> String {
    let (name, field) = (&resource.name, &field.name);
    format!(
        "\n#[tokio::test]\nasync fn refuse_un_contenu_invalide() {{\nlet service = {name}Service::new(Arc::new(Mock{name}Repository::default()));\nfor text in [\" \".to_owned(), \"x\".repeat(256)] {{\nlet mut content = content();\ncontent.{field} = text;\nlet error = service.create(content).await.unwrap_err();\nassert_eq!(error.kind, ErrorKind::Invalid);\nassert!(error.fields.contains_key(\"{field}\"));\n}}\n}}\n"
    )
}

fn invalid_http(field: &Field) -> String {
    format!(
        "let mut empty = {{{{call_body}}}};\nempty[\"{0}\"] = json!(\" \");\nlet (status, error) = app.post(PATH, empty).await;\nassert_eq!((status, &error[\"fields\"][\"{0}\"]), (422, &json!(\"est obligatoire\")));\n",
        field.name
    )
}
