//! Stockage dans MongoDB, choisi pour un module entier.

use imbolo_manifest::Database;

use super::links::pascal;
use super::{Field, FieldType, Resource, search};
use crate::ScaffoldError;

/// Refuse ce que ce stockage ne sait pas encore garder, avant toute écriture.
pub(super) fn validate(resource: &Resource) -> Result<(), ScaffoldError> {
    if resource.database != Database::Mongodb {
        return Ok(());
    }
    let refuse = |what: &str| {
        Err(ScaffoldError::InvalidResource(format!(
            "{what} : pas encore possible dans un module MongoDB, choisir une base SQL pour ce module"
        )))
    };
    if let Some(field) = resource.fields.iter().find(|field| field.target.is_some()) {
        return refuse(&format!("lien « {} »", field.name));
    }
    if let Some(file) = resource.files.first() {
        return refuse(&format!("fichier joint « {} »", file.name));
    }
    Ok(())
}

/// Valeurs du modèle de stockage et de la bibliothèque d'un module.
pub(super) fn values(resource: &Resource) -> Vec<(&'static str, String)> {
    let is_documents = resource.database == Database::Mongodb;
    let [feature, connection, migrations] = if is_documents {
        [
            "imbolo-data = { workspace = true, features = [\"mongodb\"] }",
            "mongo::Database",
            "mongo::Migrations",
        ]
    } else {
        [
            "imbolo-data.workspace = true",
            "sea_orm::DatabaseConnection",
            "migration::Migrations",
        ]
    };
    let name = connection.rsplit("::").next().unwrap_or(connection);
    let imports = if is_documents {
        "use imbolo_data::mongo::{Database, Migrations};\n".to_owned()
    } else {
        format!("use imbolo_data::{migrations};\nuse imbolo_data::{connection};\n")
    };
    let mut values = vec![
        ("{{data_dependency}}", feature.to_owned()),
        ("{{data_imports}}", imports),
        ("{{connection}}", name.to_owned()),
    ];
    if is_documents {
        values.extend(storage(resource));
    }
    values
}

fn storage(resource: &Resource) -> Vec<(&'static str, String)> {
    let fields = &resource.fields;
    let each = |line: &dyn Fn(&Field) -> String| fields.iter().map(line).collect::<String>();
    let indexes: Vec<_> = fields.iter().filter_map(index).collect();
    let import = if indexes.is_empty() { "" } else { "Index, " };
    let sorts = search::sorts(resource).into_iter().map(|field| {
        let name = pascal(&field.name);
        format!("{{{{Name}}}}Sort::{name} => \"{}\",\n", field.name)
    });
    let (filter, function) = if search::has_form(resource) {
        ("matching(search)", matching(resource))
    } else {
        ("Filter::new()", String::new())
    };
    vec![
        ("{{document_fields}}", each(&document_field)),
        (
            "{{to_document}}",
            each(&|f| format!("{0}: content.{0}{1},\n", f.name, f.conversion())),
        ),
        ("{{filter_function}}", function),
        ("{{filter}}", filter.to_owned()),
        ("{{sort_fields}}", sorts.collect()),
        ("{{document_indexes}}", indexes.join(", ")),
        ("{{index_import}}", import.to_owned()),
    ]
}

fn document_field(field: &Field) -> String {
    let attribute = if field.optional {
        "#[serde(default, skip_serializing_if = \"Option::is_none\")]\n"
    } else {
        ""
    };
    format!("{attribute}{}: {},\n", field.name, field.row_type())
}

fn index(field: &Field) -> Option<String> {
    let kind = match (field.details.is_unique, field.details.is_indexed) {
        (true, _) => "unique",
        (false, true) => "plain",
        (false, false) => return None,
    };
    Some(format!("Index::{kind}(\"{}\")", field.name))
}

fn matching(resource: &Resource) -> String {
    let texts = search::texts(resource).into_iter();
    let texts: Vec<_> = texts.map(|field| format!("\"{}\"", field.name)).collect();
    let containing = if texts.is_empty() {
        String::new()
    } else {
        format!(".containing(&search.search, &[{}])", texts.join(", "))
    };
    let equal = search::filters(resource).map(|field| {
        let value = if field.kind == FieldType::Text {
            ".as_deref()"
        } else {
            ""
        };
        format!(".equal(\"{0}\", search.{0}{value})", field.name)
    });
    let equal: String = equal.collect();
    format!(
        "/// Éléments qui répondent aux critères.\nfn matching(search: &{{{{Name}}}}Search) -> Filter {{\n    Filter::new(){containing}{equal}\n}}\n\n"
    )
}
