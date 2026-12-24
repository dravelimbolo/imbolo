//! Valeurs des écrans d'un client, écrites en TypeScript.

mod angular;
mod choices;
mod files;
mod react;
mod search;
mod vue;

use super::pages::label;
use super::{Field, FieldType, Resource};

const ERRORS_IMPORT: &str = "import { fieldsOf } from \"../../../api/call\";\n";

const INPUT_IMPORT: &str = "import { instantInput } from \"../../../api/display\";\n";

const ROLE_IMPORT: &str = "import { hasRole } from \"../../../api/session\";\nimport { useSession } from \"../../../app/session\";\n";
const READER_TEST: &str = r#"
test("ne montre aucune action sans le rôle nécessaire", async () => {
  open(PATH, {
    "GET /auth/moi": [200, { id: 2, roles: [] }],
    [`GET ${PATH}`]: [200, [ITEM], { "x-total-count": "1" }],
  });
  await screen.findByRole("table");
  expect(screen.queryByRole("link", { name: /Modifier|Ajouter/ })).toBeNull();
});

test("demande la connexion, puis revient", async () => {
  const { address } = open(`${PATH}?page=1`, {
    "GET /auth/moi": [401, { kind: "unauthenticated", message: "refusé" }],
  });
  await screen.findByRole("heading", { name: "Se connecter" });
  expect(address().searchParams.get("suite")).toBe(`${PATH}?page=1`);
});
"#;

fn when(condition: bool, text: &str) -> String {
    if condition { text } else { "" }.to_owned()
}

impl Resource {
    /// Remplit un modèle d'écran.
    pub(crate) fn fill_client(&self, template: &str) -> String {
        let names = [
            ("{{module}}", self.module.clone()),
            ("{{plural}}", self.plural.clone()),
            ("{{Name}}", self.name.clone()),
            (
                "{{Sdk}}",
                pascal(&format!("{}_{}", self.module, self.plural)),
            ),
            ("{{title}}", label(&self.plural)),
            ("{{label}}", label(&self.snake_name())),
            ("{{is_public}}", self.is_public.to_string()),
        ];
        let values = self
            .lines()
            .into_iter()
            .chain(files::values(self))
            .chain(search::values(self))
            .chain(choices::values(self));
        let values = values
            .chain(react::values(self))
            .chain(vue::values(self))
            .chain(angular::values(self));
        let values = values.chain(names);
        values.fold(template.to_owned(), |text, (from, to)| {
            text.replace(from, &to)
        })
    }

    fn lines(&self) -> Vec<(&'static str, String)> {
        let each = |line: &dyn Fn(&Field) -> String| self.fields.iter().map(line).collect();
        let mut readers: Vec<_> = self.fields.iter().map(reader).collect();
        readers.sort_unstable();
        readers.dedup();
        let samples: Vec<_> = self
            .fields
            .iter()
            .map(|field| format!("{}: {}", field.name, field.json_sample()))
            .collect();
        vec![
            ("{{form_imports}}", readers.join(", ")),
            (
                "{{form_fields}}",
                each(&|f| format!("  {0}: {1}(form, \"{0}\"),\n", f.name, reader(f))),
            ),
            ("{{json_sample}}", samples.join(", ")),
            ("{{fill}}", each(&fill)),
            ("{{first_field}}", self.fields[0].name.clone()),
            ("{{errors_import}}", when(self.has_errors(), ERRORS_IMPORT)),
            ("{{display_functions}}", self.displays().join(", ")),
            ("{{input_import}}", when(self.has_instant(), INPUT_IMPORT)),
            ("{{field_error}}", self.field_error()),
            ("{{role_import}}", when(!self.is_public, ROLE_IMPORT)),
            ("{{reader_test}}", when(!self.is_public, READER_TEST)),
        ]
    }

    /// Vérifie que l'erreur est reliée à son champ, si le premier peut en montrer une.
    fn field_error(&self) -> String {
        let first = &self.fields[0];
        if !shows_error(first) {
            return String::new();
        }
        format!(
            "  const field = screen.getByLabelText(\"{}\");\n  expect(field.getAttribute(\"aria-invalid\")).toBe(\"true\");\n",
            full_label(first)
        )
    }

    /// `Case` et `OuiNon` n'affichent pas d'erreur : ces saisies ne peuvent pas être incorrectes.
    fn has_errors(&self) -> bool {
        self.fields.iter().any(shows_error)
    }

    fn has_instant(&self) -> bool {
        let mut fields = self.fields.iter();
        fields.any(|field| field.kind == FieldType::Instant)
    }

    /// Fonctions d'affichage employées, dans l'ordre alphabétique.
    fn displays(&self) -> Vec<&'static str> {
        let mut functions: Vec<_> = self.fields.iter().map(display).collect();
        functions.sort_unstable();
        functions.dedup();
        functions
    }

    fn components(&self) -> Vec<&'static str> {
        let mut components: Vec<_> = self.fields.iter().map(component).collect();
        components.sort_unstable();
        components.dedup();
        components
    }
}

/// `catalogue_ligne` devient `CatalogueLigne`, comme dans les fonctions produites depuis OpenAPI.
fn pascal(name: &str) -> String {
    name.split('_').map(label).collect()
}

fn reader(field: &Field) -> &'static str {
    match (field.kind, field.optional) {
        (FieldType::Text | FieldType::Date, false) => "text",
        (FieldType::Text | FieldType::Date, true) => "optionalText",
        (FieldType::Integer | FieldType::Link, false) => "integer",
        (FieldType::Integer | FieldType::Link, true) => "optionalInteger",
        (FieldType::Boolean, false) => "flag",
        (FieldType::Boolean, true) => "optionalFlag",
        (FieldType::Instant, false) => "instant",
        (FieldType::Instant, true) => "optionalInstant",
    }
}

/// Fonction qui affiche une valeur.
fn display(field: &Field) -> &'static str {
    match field.kind {
        FieldType::Date => "shownDate",
        FieldType::Instant => "shownInstant",
        _ => "shown",
    }
}

/// Valeur montrée dans une liste. Un lien montre le nom de l'élément, pas son identifiant.
fn displayed(field: &Field) -> String {
    format!("{}(item.{})", display(field), field.base())
}

/// Attribut propre au type d'un `Champ`.
fn attributes(field: &Field) -> impl Iterator<Item = &'static str> {
    let attribute = match field.kind {
        FieldType::Integer => Some("type=\"number\""),
        FieldType::Date => Some("type=\"date\""),
        FieldType::Instant => Some("type=\"datetime-local\""),
        FieldType::Text | FieldType::Boolean | FieldType::Link => None,
    };
    attribute.into_iter()
}

/// Aide affichée sous le libellé d'un `Champ`.
fn help(field: &Field) -> Option<&'static str> {
    (field.kind == FieldType::Integer).then_some("Nombre entier")
}

/// Valeur de départ d'une saisie, lue à `path`.
fn start(field: &Field, path: &str) -> String {
    if field.kind == FieldType::Instant {
        format!("instantInput({path})")
    } else {
        path.to_owned()
    }
}

fn shows_error(field: &Field) -> bool {
    ["Champ", "Choix"].contains(&component(field))
}

fn component(field: &Field) -> &'static str {
    match (field.kind, field.optional) {
        (FieldType::Boolean, false) => "Case",
        (FieldType::Boolean, true) => "OuiNon",
        (FieldType::Link, _) => "Choix",
        _ => "Champ",
    }
}

/// Saisie d'un champ dans le test, comme le ferait une personne.
fn fill(field: &Field) -> String {
    let target = format!("screen.getByLabelText(\"{}\")", full_label(field));
    match (field.kind, field.optional) {
        (FieldType::Text, _) => format!("  await user.type({target}, \"Exemple\");\n"),
        (FieldType::Integer, _) => format!("  await user.type({target}, \"42\");\n"),
        (FieldType::Link, _) => format!(
            "  await screen.findByRole(\"option\", {{ name: \"Choix {}\" }});\n  await user.selectOptions({target}, \"42\");\n",
            field.base()
        ),
        (FieldType::Date, _) => format!("  await user.type({target}, \"2026-07-14\");\n"),
        (FieldType::Instant, _) => {
            format!(
                "  await user.type({target}, instantInput({}));\n",
                field.json_sample()
            )
        }
        (FieldType::Boolean, false) => format!("  await user.click({target});\n"),
        (FieldType::Boolean, true) => {
            let select = target.replacen('(', "<HTMLSelectElement>(", 1);
            // Sans valeur, le choix de départ n'est ni oui ni non.
            format!(
                "  expect({select}.value).toBe(\"\");\n  await user.selectOptions({target}, \"true\");\n"
            )
        }
    }
}

/// Libellé affiché, exact : « Nom » ne doit pas désigner aussi « Nom complet ».
fn full_label(field: &Field) -> String {
    let suffix = if field.optional { " (facultatif)" } else { "" };
    field.label() + suffix
}
