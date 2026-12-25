//! Valeurs d'exemple des tests d'un projet, avec les éléments liés à créer d'abord.

use std::fmt::Write as _;

use super::Resource;
use super::links::Link;
use super::{Field, unique};

const CREATED: &str = "async fn created(app: &App, path: &str, body: Value) -> Value {\n    let (status, created) = app.post(path, body).await;\n    assert_eq!(status, 201, \"{created}\");\n    created[\"id\"].clone()\n}\n";
const FIELDS_START: &str = "    let fields = form(&app).await;\n    let fields: Vec<_> = fields.iter().map(|(name, value)| (*name, value.as_str())).collect();\n    let fields = fields.as_slice();\n";

pub(super) fn values(resource: &Resource, links: &[Link<'_>]) -> Vec<(&'static str, String)> {
    let has_unique = unique::has_unique(resource);
    let texts = if links.is_empty() && !has_unique {
        simple(resource)
    } else {
        linked(resource, links)
    };
    let names = [
        "{{body}}",
        "{{fields_source}}",
        "{{call_body}}",
        "{{expected_links}}",
        "{{links_http_test}}",
        "{{fields_start}}",
        "{{FIELDS}}",
    ];
    let again = if has_unique {
        // Le premier élément garde ses valeurs uniques.
        texts[5].clone()
    } else {
        String::new()
    };
    let again = ("{{fields_again}}", again);
    names.into_iter().zip(texts).chain([again]).collect()
}

/// Sans lien, les valeurs sont fixes.
fn simple(resource: &Resource) -> [String; 7] {
    let fields = resource.fields.iter();
    let form = fields.map(|field| format!("(\"{}\", \"{}\")", field.name, field.form_sample()));
    let form = form.collect::<Vec<_>>().join(", ");
    let sample = sample(resource, "", &mut String::new()).join(", ");
    let body = format!("fn body() -> Value {{\n    json!({{ {sample} }})\n}}\n\n");
    let fields = format!("const FIELDS: &[(&str, &str)] = &[{form}];\n\n{body}");
    [
        body,
        fields,
        "body()".to_owned(),
        String::new(),
        String::new(),
        String::new(),
        "FIELDS".to_owned(),
    ]
}

fn linked(resource: &Resource, links: &[Link<'_>]) -> [String; 7] {
    let mut statements = String::new();
    let sample = sample(resource, "", &mut statements).join(", ");
    let unique = unique::function(resource);
    let body = if links.is_empty() {
        format!("{unique}fn body() -> Value {{\n    json!({{ {sample} }})\n}}\n\n")
    } else {
        format!(
            "{unique}/// Crée d'abord les éléments liés.\nasync fn body(app: &App) -> Value {{\n{statements}    json!({{ {sample} }})\n}}\n\n{CREATED}\n"
        )
    };
    let form = resource.fields.iter().map(|field| {
        let name = &field.name;
        if field.target.is_some() || field.is_unique_number() {
            format!("(\"{name}\", body[\"{name}\"].to_string())")
        } else if field.details.is_unique {
            format!("(\"{name}\", body[\"{name}\"].as_str().unwrap().to_owned())")
        } else {
            format!("(\"{name}\", \"{}\".to_owned())", field.form_sample())
        }
    });
    let form = form.collect::<Vec<_>>().join(", ");
    let [parameter, argument, read] = if links.is_empty() {
        ["()", "form()", "body()"]
    } else {
        ["(app: &App)", "form(&app).await", "body(app).await"]
    };
    let wait = if links.is_empty() { "" } else { "async " };
    let fields = format!(
        "{body}{wait}fn form{parameter} -> Vec<(&'static str, String)> {{\n    let body = {read};\n    vec![{form}]\n}}\n\n"
    );
    let expected = links.iter().map(|link| {
        let (name, field) = (link.name(), &link.field.name);
        let shown = match link.target.shown() {
            Some(shown) if shown.details.is_unique => return read_shown(link, shown),
            Some(shown) => shown.json_sample(),
            None => format!("body[\"{field}\"].to_string()"),
        };
        format!("    expected[\"{name}\"] = json!({shown});\n")
    });
    [
        body,
        fields,
        if links.is_empty() {
            "body()"
        } else {
            "body(&app).await"
        }
        .to_owned(),
        expected.collect(),
        links.first().map(link_test).unwrap_or_default(),
        FIELDS_START.replace("form(&app).await", argument),
        "fields".to_owned(),
    ]
}

/// Nom affiché pour un lien, quand il change à chaque test.
fn read_shown(link: &Link<'_>, shown: &Field) -> String {
    let target = link.resource();
    format!(
        "    let linked = format!(\"/api/v1/{}/{}/{{}}\", body[\"{}\"]);\n    expected[\"{}\"] = app.get(&linked).await.1[\"{}\"].clone();\n",
        target.module,
        target.plural,
        link.field.name,
        link.name(),
        shown.name
    )
}

/// Valeurs en JSON. La création de chaque élément visé s'ajoute à `statements`.
fn sample(resource: &Resource, prefix: &str, statements: &mut String) -> Vec<String> {
    let fields = resource.fields.iter().map(|field| {
        let name = &field.name;
        let target = field.target.as_ref();
        let Some(target) = target.and_then(|target| target.resource.as_deref()) else {
            let value = field.unique_sample();
            return format!(
                "\"{name}\": {}",
                value.unwrap_or_else(|| field.json_sample())
            );
        };
        let variable = format!("{prefix}{name}");
        let prefix = format!("{prefix}{}_", field.base());
        let values = sample(target, &prefix, statements).join(", ");
        let _ = writeln!(
            statements,
            "    let {variable} = created(app, \"/api/v1/{}/{}\", json!({{ {values} }})).await;",
            target.module, target.plural
        );
        format!("\"{name}\": {variable}")
    });
    fields.collect()
}

/// Un lien inconnu est refusé, et un élément employé ne se supprime pas.
fn link_test(link: &Link<'_>) -> String {
    let (field, target) = (&link.field.name, link.resource());
    let path = format!("/api/v1/{}/{}", target.module, target.plural);
    format!(
        r#"
#[tokio::test]
async fn protege_les_elements_lies() {{
{{{{start}}}}    let body = body(&app).await;
    let mut unknown = body.clone();
    unknown["{field}"] = json!(i64::MAX);
    let (status, error) = app.post(PATH, unknown).await;
    let expected = json!("cet élément n'existe pas");
    assert_eq!((status, &error["fields"]["{field}"]), (422, &expected));

    let id = created(&app, PATH, body.clone()).await;
    let linked = format!("{path}/{{}}", body["{field}"]);
    assert_eq!(app.delete(&linked).await.0, 409);
    let choices = format!("{{PATH}}/choix/{field}?current={{}}", body["{field}"]);
    let (status, choices) = app.get(&choices).await;
    assert_eq!(status, 200);
    let mut choices = choices.as_array().unwrap().iter();
    assert!(choices.any(|choice| choice["id"] == body["{field}"]));

    assert_eq!(app.delete(&format!("{{PATH}}/{{id}}")).await.0, 204);
    assert_eq!(app.delete(&linked).await.0, 204);
}}
"#
    )
}
