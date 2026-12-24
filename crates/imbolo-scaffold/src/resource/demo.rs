//! Code qui crée des exemples de chaque ressource d'un module.

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::path::Path;

use imbolo_manifest::{Layout, Manifest};

use super::render::path;
use super::target::Target;
use super::{Field, FieldType, Resource};
use crate::ScaffoldError;

const TEMPLATE: &str = include_str!("../../templates/resource/demo.rs.txt");
const FIRST_DAY: &str =
    "/// 1er janvier 2026, en jours depuis 1970.\nconst FIRST_DAY: i64 = 20_454;\n";

/// Contenu de `demo.rs`, avec les éléments visés par un lien créés d'abord.
pub(crate) fn content(
    root: &Path,
    manifest: &Manifest,
    module: &str,
) -> Result<String, ScaffoldError> {
    let refuse = |message: String| Err(ScaffoldError::InvalidResource(message));
    let Some(content) = manifest.modules().get(module) else {
        return refuse(format!("le module « {module} » n'existe pas"));
    };
    if content.resources.is_empty() {
        return refuse(format!(
            "le module « {module} » n'a pas de ressource créée par fw generate resource"
        ));
    }
    let mut resources = Vec::new();
    for name in &content.resources {
        let Some(resource) = Resource::read(root, manifest, module, name)? else {
            return refuse(format!(
                "la requête de {name} a été réécrite à la main : écrire aussi les exemples à la main"
            ));
        };
        resources.push(resource);
    }
    let Some(resources) = ordered(resources) else {
        return refuse(format!(
            "les liens du module « {module} » forment une boucle"
        ));
    };
    let style = manifest.architecture().code;
    let mut parts = Parts::default();
    for resource in &resources {
        let is_emitter =
            imbolo_codegen::repository_emits(root, module, style, &resource.snake_name())?;
        parts.add(style.layout(), resource, is_emitter);
    }
    Ok(parts.render())
}

/// Une petite fonction par ressource : un grand module garde des fonctions courtes.
#[derive(Default)]
struct Parts {
    counts: Vec<String>,
    calls: String,
    functions: String,
    emits: bool,
}

impl Parts {
    fn add(&mut self, layout: Layout, resource: &Resource, is_emitter: bool) {
        self.emits |= is_emitter;
        let (parameter, argument, events) = if is_emitter {
            (", events: &Events", ", events", ", events.clone()")
        } else {
            ("", "", "")
        };
        let (name, title) = (resource.snake_name(), &resource.name);
        let (service, storage) = (path(layout.service), path(layout.storage));
        self.counts.push(format!(
            "{name}_service(database{argument}).count(&Default::default()).await? > 0"
        ));
        let (mut parameters, mut arguments) = targets(resource);
        let content = fields(resource);
        if content.contains("number") {
            parameters.insert_str(0, ", number: i64");
            arguments.insert_str(0, ", number");
        }
        let sent = if is_emitter { ", &events" } else { "" };
        let _ = writeln!(
            self.calls,
            "let {name}_id = add_{name}(&database{sent}{arguments}).await?;"
        );
        let _ = write!(
            self.functions,
            "
fn {name}_service(database: &DatabaseConnection{parameter}) -> std::sync::Arc<{service}::{name}::{title}Service> {{
    {service}::{name}::service({storage}::{name}::repository(database.clone(){events}))
}}

async fn add_{name}(database: &DatabaseConnection{parameter}{parameters}) -> imbolo_runtime::Result<i64> {{
    let content = {}::{name}::{title}Content {{ {} }};
    let saved = {name}_service(database{argument}).create(content).await?;
    Ok(saved.id)
}}
",
            path(layout.model),
            content
        );
    }

    fn render(self) -> String {
        // Un identifiant que personne ne vise n'est pas gardé.
        let calls = self.calls.lines().map(|line| {
            let (variable, call) = line.split_once(" = ").unwrap_or_default();
            let variable = variable.trim_start_matches("let ");
            let is_used = self.calls.contains(&format!(", {variable}"));
            if is_used { line } else { call }
        });
        let calls: String = calls.collect();
        let first_day = if self.functions.contains("FIRST_DAY") {
            FIRST_DAY
        } else {
            ""
        };
        let [import, owned, parameter, argument] = if self.emits {
            [
                "use imbolo_data::events::Events;\n",
                ", events: Events",
                ", events: &Events",
                ", &events",
            ]
        } else {
            [""; 4]
        };
        let values = [
            ("{{first_day}}", first_day),
            ("{{import}}", import),
            ("{{owned_events}}", owned),
            ("{{events}}", parameter),
            ("{{sent_events}}", argument),
            ("{{counts}}", &self.counts.join(" || ")),
            ("{{calls}}", &calls),
            ("{{functions}}", &self.functions),
        ];
        let text = TEMPLATE.to_owned();
        values
            .iter()
            .fold(text, |text, (from, to)| text.replace(from, to))
    }
}

/// Place chaque ressource après celles qu'elle vise. `None` si c'est impossible.
fn ordered(mut waiting: Vec<Resource>) -> Option<Vec<Resource>> {
    let mut placed: Vec<Resource> = Vec::new();
    while !waiting.is_empty() {
        let is_ready = |resource: &Resource| {
            let mut targets = resource.fields.iter().filter_map(|f| f.target.as_ref());
            targets.all(|target| placed.iter().any(|other| other.name == target.name))
        };
        let next = waiting.iter().position(is_ready)?;
        placed.push(waiting.remove(next));
    }
    Some(placed)
}

/// Paramètres et arguments qui donnent les éléments visés, une fois chacun.
fn targets(resource: &Resource) -> (String, String) {
    let targets = resource.fields.iter().filter_map(|f| f.target.as_ref());
    let names: BTreeSet<_> = targets.map(Target::snake_name).collect();
    let (mut parameters, mut arguments) = (String::new(), String::new());
    for name in names {
        let _ = write!(parameters, ", {name}_id: i64");
        let _ = write!(arguments, ", {name}_id");
    }
    (parameters, arguments)
}

fn fields(resource: &Resource) -> String {
    // Le premier texte est celui que montrent les liens.
    let shown = |field: &&Field| field.kind == FieldType::Text && !field.optional;
    let shown = resource.fields.iter().find(shown);
    let fields = resource.fields.iter().map(|field| {
        let title = if Some(field) == shown {
            resource.label()
        } else {
            field.label()
        };
        let (name, value) = (&field.name, value(field, &title));
        if *name == value {
            value
        } else {
            format!("{name}: {value}")
        }
    });
    fields.collect::<Vec<_>>().join(", ")
}

/// Valeur qui change à chaque exemple, pour que les tris et la recherche se voient.
fn value(field: &Field, title: &str) -> String {
    let value = match (&field.target, field.kind) {
        (Some(target), _) => format!("{}_id", target.snake_name()),
        (None, FieldType::Text) => format!("format!(\"{title} {{number}}\")"),
        (None, FieldType::Integer | FieldType::Link) => "number * 10".to_owned(),
        (None, FieldType::Boolean) => "number % 2 == 0".to_owned(),
        (None, FieldType::Date) => {
            "imbolo_runtime::time::Date::from_days(FIRST_DAY + number)?".to_owned()
        }
        (None, FieldType::Instant) => {
            "imbolo_runtime::time::Instant::from_seconds((FIRST_DAY + number) * 86_400)?".to_owned()
        }
    };
    if field.optional {
        format!("Some({value})")
    } else {
        value
    }
}

#[cfg(test)]
mod tests {
    use imbolo_manifest::{CodeStyle, Database};

    use super::*;

    /// Limite de `fw check` dans les projets.
    const MAXIMUM_LINES: usize = 60;

    #[test]
    fn un_grand_module_garde_des_fonctions_courtes() {
        let mut parts = Parts::default();
        for index in 0..12 {
            let text = |name: String| Field {
                name,
                kind: FieldType::Text,
                optional: false,
                target: None,
                label: None,
            };
            let resource = Resource {
                name: format!("Ressource{index}"),
                module: "catalogue".to_owned(),
                plural: format!("ressources{index}"),
                database: Database::Sqlite,
                is_public: true,
                fields: (0..8).map(|field| text(format!("texte{field}"))).collect(),
                files: Vec::new(),
                labels: crate::resource::Labels::default(),
            };
            parts.add(CodeStyle::NTiers.layout(), &resource, index == 0);
        }
        let code = imbolo_codegen::format_rust(Path::new("."), &parts.render()).unwrap();
        let functions: Vec<_> = code.split("\n}\n").collect();
        assert!(functions.len() > 24, "{code}");
        for function in functions {
            assert!(function.lines().count() <= MAXIMUM_LINES, "{function}");
        }
    }
}
