//! Valeurs uniques et recherches accélérées : index de la base et tests.

use super::{Field, Resource};

const REFUSED: &str = "/// Nomme le champ dont la valeur est déjà prise.
fn refused(cause: &DbErr) -> imbolo_runtime::Error {
    imbolo_data::unique::error(cause, TABLE, &[{columns}])
}

";
/// Nombre de douze chiffres au plus, différent à chaque appel : les tests partagent une base.
const UNIQUE: &str = "/// Nombre différent à chaque appel : les tests partagent la même base.
fn unique() -> i64 {
    static CALLS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let call = CALLS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let start = std::time::UNIX_EPOCH.elapsed().unwrap().as_nanos();
    i64::try_from((start + u128::from(call)) % 1_000_000_000_000).unwrap()
}

";

fn unique(resource: &Resource) -> impl Iterator<Item = &Field> {
    let fields = resource.fields.iter();
    fields.filter(|field| field.details.is_unique)
}

pub(super) fn has_unique(resource: &Resource) -> bool {
    unique(resource).next().is_some()
}

/// Fonction des tests, si la ressource ou un élément à créer avant elle a une valeur unique.
pub(super) fn function(resource: &Resource) -> &'static str {
    if needs_function(resource) { UNIQUE } else { "" }
}

fn needs_function(resource: &Resource) -> bool {
    let mut fields = resource.fields.iter();
    fields.any(|field| {
        let target = field.target.as_ref();
        let target = target.and_then(|target| target.resource.as_deref());
        field.unique_sample().is_some() || target.is_some_and(needs_function)
    })
}

pub(super) fn values(resource: &Resource) -> Vec<(&'static str, String)> {
    let columns: Vec<_> = unique(resource)
        .map(|field| format!("\"{}\"", field.name))
        .collect();
    let function = if columns.is_empty() {
        String::new()
    } else {
        REFUSED.replace("{columns}", &columns.join(", "))
    };
    let refused = if columns.is_empty() {
        "imbolo_data::error"
    } else {
        "refused"
    };
    let indexes = resource.fields.iter().filter_map(|field| {
        let function = match (field.details.is_unique, field.details.is_indexed) {
            (true, _) => "unique",
            (false, true) => "links",
            (false, false) => return None,
        };
        Some(format!(
            "?;\n        imbolo_data::{function}::create_index(manager, TABLE, \"{}\").await",
            field.name
        ))
    });
    vec![
        ("{{refused_function}}", function),
        ("{{refused}}", refused.to_owned()),
        ("{{field_indexes}}", indexes.collect()),
    ]
}

/// Rempli avant les valeurs d'exemple, qu'il contient.
pub(super) fn tests(resource: &Resource) -> (&'static str, String) {
    let test = unique(resource).next().map(test);
    ("{{unique_test}}", test.unwrap_or_default())
}

fn test(field: &Field) -> String {
    let name = &field.name;
    format!(
        r#"
#[tokio::test]
async fn refuse_une_valeur_deja_prise() {{
{{{{start}}}}    let first = {{{{call_body}}}};
    assert_eq!(app.post(PATH, first.clone()).await.0, 201);
    let mut second = {{{{call_body}}}};
    second["{name}"] = first["{name}"].clone();
    let (status, error) = app.post(PATH, second).await;
    let expected = json!("cette valeur existe déjà");
    assert_eq!((status, &error["fields"]["{name}"]), (409, &expected));
}}
"#
    )
}
