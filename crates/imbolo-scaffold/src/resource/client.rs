//! Valeurs des écrans d'un client, écrites en TypeScript.

mod angular;
mod choices;
mod files;
mod headers;
mod react;
mod screens;
mod search;
mod syntax;
mod vue;

use super::pages::label;
use super::{Field, FieldType, Resource, Shape, TextFormat, rules, shape};

const ERRORS_IMPORT: &str = "import { fieldsOf } from \"../../../api/call\";\n";

const INPUT_IMPORT: &str = "import { instantInput } from \"../../../api/display\";\n";

const ROLE_IMPORT: &str = "import { rightsOn } from \"../../../api/session\";\nimport { useSession } from \"../../../app/session\";\n";
const ROW_ACTIONS_TEST: &str = r#"  screen.getByText("{{title}}, page 1 sur 2");
  screen.getByRole("link", { name: "Modifier l'élément 3" });
  screen.getByRole("link", { name: "Supprimer l'élément 3" });
"#;
const READER_TEST: &str = r#"
const member = (...actions: string[]) => ({
  id: 2,
  roles: [],
  permissions: actions.map((action) => `{{module}}.{{plural}}.${action}`),
});

test("montre seulement les actions permises", async () => {
  const { user } = open(PATH, {
    "GET /auth/moi": [200, member("voir", "supprimer")],
    [`GET ${PATH}`]: [200, [ITEM], { "x-total-count": "1" }],
    [`GET ${PATH}/3`]: [200, ITEM],
  });
  const link = await sheet();
  menu().getByRole("link", { name: "{{title}}" });
  expect(screen.queryByRole("link", { name: /Modifier|Ajouter/ })).toBeNull();
  await user.click(link);
  await screen.findByRole("link", { name: "Supprimer" });
  expect(screen.queryByRole("link", { name: "Modifier" })).toBeNull();
});

test("retire du menu un écran interdit", async () => {
  open("/", { "GET /auth/moi": [200, member("ajouter")] });
  await screen.findByRole("button", { name: "Se déconnecter" });
  expect(screen.queryByRole("link", { name: "{{title}}" })).toBeNull();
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
            ("{{title}}", self.title()),
            ("{{label}}", self.label()),
            ("{{is_public}}", self.is_public.to_string()),
            (
                "{{screen_permission}}",
                if self.is_public {
                    String::new()
                } else {
                    format!("  permission: \"{}.voir\",\n", self.scope())
                },
            ),
        ];
        let values = self
            .lines()
            .into_iter()
            .chain(files::values(self))
            .chain(screens::values(self))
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
            ("{{test_events}}", when(self.has_color(), "fireEvent, ")),
            ("{{first_field}}", self.fields[0].name.clone()),
            ("{{errors_import}}", when(self.has_errors(), ERRORS_IMPORT)),
            ("{{display_functions}}", self.displays().join(", ")),
            ("{{input_import}}", when(self.has_instant(), INPUT_IMPORT)),
            ("{{field_error}}", self.field_error()),
            ("{{role_import}}", when(!self.is_public, ROLE_IMPORT)),
            (
                "{{row_actions_test}}",
                when(shape(self) == Shape::Table, ROW_ACTIONS_TEST),
            ),
            ("{{reader_test}}", when(!self.is_public, READER_TEST)),
        ]
    }

    /// Vérifie que l'erreur est reliée à son champ, si le premier peut en montrer une.
    fn field_error(&self) -> String {
        let first = &self.fields[0];
        if !shows_error(first) {
            return String::new();
        }
        if first.is_many() {
            return format!(
                "  const field = screen.getByRole(\"group\", {{ name: \"{}\" }});\n  expect(field.getAttribute(\"aria-describedby\")).toBe(\"{}-erreur\");\n",
                full_label(first),
                first.name
            );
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

    fn has_color(&self) -> bool {
        let is_picker = |field: &Field| field.input_type() == Some("color");
        self.fields.iter().any(is_picker)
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
        (FieldType::Text | FieldType::Decimal | FieldType::Date | FieldType::Time, false) => "text",
        (FieldType::Text | FieldType::Decimal | FieldType::Date | FieldType::Time, true) => {
            "optionalText"
        }
        (FieldType::Integer | FieldType::Link, false) => "integer",
        (FieldType::Integer | FieldType::Link, true) => "optionalInteger",
        (FieldType::Links, _) => "integers",
        (FieldType::Boolean, false) => "flag",
        (FieldType::Boolean, true) => "optionalFlag",
        (FieldType::Instant, false) => "instant",
        (FieldType::Instant, true) => "optionalInstant",
    }
}

/// Fonction qui affiche une valeur.
fn display(field: &Field) -> &'static str {
    match field.kind {
        FieldType::Decimal => "shownDecimal",
        FieldType::Links => "shownList",
        FieldType::Date => "shownDate",
        FieldType::Instant => "shownInstant",
        _ if field.is_format(TextFormat::Choice) => "shownChoice",
        _ => "shown",
    }
}

/// Valeur montrée dans une liste. Un lien montre le nom de l'élément, pas son identifiant.
fn displayed(field: &Field) -> String {
    format!("{}(item.{})", display(field), field.base())
}

/// Attributs propres au type d'un `Champ`.
fn attributes(field: &Field) -> impl Iterator<Item = String> {
    let kind = field.input_type();
    let kind = kind.map(|kind| format!("type=\"{kind}\""));
    let step = field.step().map(|step| format!("step=\"{step}\""));
    kind.into_iter().chain(step)
}

/// Valeurs proposées par une `Liste`.
fn choices_list(field: &Field, quote: char) -> String {
    rules::list(&field.details.choices, quote)
}

/// Valeur de départ d'une saisie, lue à `path` ou donnée par `default`.
fn start(field: &Field, path: &str, quote: char) -> String {
    if field.kind == FieldType::Instant {
        return format!("instantInput({path})");
    }
    match (&field.details.default, field.kind) {
        (Some(value), FieldType::Text | FieldType::Decimal | FieldType::Time) => {
            format!("{path} ?? {quote}{value}{quote}")
        }
        (Some(value), _) => format!("{path} ?? {value}"),
        (None, _) => path.to_owned(),
    }
}

fn shows_error(field: &Field) -> bool {
    ["Cases", "Champ", "Choix", "ListeDeroulante", "Zone"].contains(&component(field))
}

fn component(field: &Field) -> &'static str {
    match (field.kind, field.optional) {
        (FieldType::Boolean, false) => "Case",
        (FieldType::Boolean, true) => "OuiNon",
        (FieldType::Link, _) => "Choix",
        (FieldType::Links, _) => "Cases",
        _ => match field.details.format {
            TextFormat::Long => "Zone",
            TextFormat::Choice => "ListeDeroulante",
            _ => "Champ",
        },
    }
}

/// Saisie d'un champ dans le test, comme le ferait une personne.
fn fill(field: &Field) -> String {
    let target = format!("screen.getByLabelText(\"{}\")", full_label(field));
    // Une valeur proposée est remplacée, comme le ferait une personne.
    let clear = match (&field.details.default, component(field)) {
        (Some(_), "Champ" | "Zone") => format!("  await user.clear({target});\n"),
        _ => String::new(),
    };
    let sample = field.form_sample();
    match (field.kind, field.optional) {
        (FieldType::Text, _) if field.is_format(TextFormat::Choice) => {
            format!("  await user.selectOptions({target}, \"{sample}\");\n")
        }
        // Un sélecteur de couleur ne se remplit pas au clavier.
        (FieldType::Text, false) if field.is_format(TextFormat::Color) => {
            format!("  fireEvent.input({target}, {{ target: {{ value: \"{sample}\" }} }});\n")
        }
        (FieldType::Text | FieldType::Integer | FieldType::Decimal | FieldType::Time, _) => {
            format!("{clear}  await user.type({target}, \"{sample}\");\n")
        }
        (FieldType::Link, _) => format!(
            "  await screen.findByRole(\"option\", {{ name: \"Choix {}\" }});\n  await user.selectOptions({target}, \"42\");\n",
            field.base()
        ),
        (FieldType::Links, _) => format!(
            "  await user.click(\n    await screen.findByRole(\"checkbox\", {{ name: \"Choix {}\" }}),\n  );\n",
            field.base()
        ),
        (FieldType::Date, _) => format!("  await user.type({target}, \"2026-07-14\");\n"),
        (FieldType::Instant, _) => {
            format!(
                "  await user.type({target}, instantInput({}));\n",
                field.json_sample()
            )
        }
        // Une case déjà cochée le reste.
        (FieldType::Boolean, false) if field.details.default.as_deref() == Some("true") => {
            String::new()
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
    // Une liste de cases peut rester vide : elle est signalée comme facultative.
    let suffix = if field.optional || field.is_many() {
        " (facultatif)"
    } else {
        ""
    };
    field.label() + suffix
}
