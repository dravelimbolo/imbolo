//! Valeurs propres aux écrans d'un client, écrites en TypeScript.

use super::pages::label;
use super::{Field, FieldType, Resource};

const ERRORS_IMPORT: &str = "import { fieldsOf } from \"../../../api/call\";\n";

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
        let values = self.lines().into_iter().chain(self.access()).chain(names);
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
        let mut components: Vec<_> = self.fields.iter().map(component).collect();
        components.sort_unstable();
        components.dedup();
        // Seul `Champ` affiche une erreur : les autres saisies ne peuvent pas être incorrectes.
        let has_errors = components.contains(&"Champ");
        let when_errors = |text: &str| if has_errors { text } else { "" }.to_owned();
        let parameter = if has_errors {
            "{ item, errors }"
        } else {
            "{ item }"
        };
        vec![
            ("{{form_imports}}", readers.join(", ")),
            (
                "{{form_fields}}",
                each(&|f| format!("  {0}: {1}(form, \"{0}\"),\n", f.name, reader(f))),
            ),
            (
                "{{headers}}",
                each(&|f| format!("      <th scope=\"col\">{}</th>\n", label(&f.name))),
            ),
            (
                "{{cells}}",
                each(&|f| format!("      <td>{{shown(item.{})}}</td>\n", f.name)),
            ),
            ("{{details}}", each(&detail)),
            ("{{inputs}}", each(&input)),
            ("{{fields_import}}", components.join(", ")),
            ("{{json_sample}}", samples.join(", ")),
            ("{{fill}}", each(&fill)),
            ("{{first_field}}", self.fields[0].name.clone()),
            (
                "{{errors_prop}}",
                when_errors("  errors: Record<string, string>;\n"),
            ),
            ("{{errors_parameter}}", parameter.to_owned()),
            (
                "{{errors_attribute}}",
                when_errors(" errors={fieldsOf(send.error)}"),
            ),
            ("{{errors_import}}", when_errors(ERRORS_IMPORT)),
            ("{{field_error}}", self.field_error()),
        ]
    }

    /// Vérifie que l'erreur est reliée à son champ, si le premier peut en montrer une.
    fn field_error(&self) -> String {
        let first = &self.fields[0];
        if component(first) != "Champ" {
            return String::new();
        }
        format!(
            "  const field = screen.getByLabelText(\"{}\");\n  expect(field.getAttribute(\"aria-invalid\")).toBe(\"true\");\n",
            full_label(first)
        )
    }

    fn access(&self) -> [(&'static str, String); 3] {
        const IMPORT: &str = "import { hasRole } from \"../../../api/session\";\nimport { useSession } from \"../../../app/session\";\n";
        const TEST: &str = r#"
test("ne montre aucune action sans le rôle nécessaire", async () => {
  open(PATH, {
    "GET /auth/moi": [200, { id: 2, roles: [] }],
    [`GET ${PATH}`]: [200, [ITEM], { "x-total-count": "1" }],
  });
  await screen.findByRole("table");
  expect(screen.queryByRole("link", { name: /Modifier|Ajouter/ })).toBeNull();
});

test("demande la connexion, puis revient", async () => {
  const { router } = open(`${PATH}?page=1`, {
    "GET /auth/moi": [401, { kind: "unauthenticated", message: "refusé" }],
  });
  await screen.findByRole("heading", { name: "Se connecter" });
  const suite = encodeURIComponent(`${PATH}?page=1`);
  expect(router.state.location.search).toBe(`?suite=${suite}`);
});
"#;
        let [import, can_write, test] = if self.is_public {
            ["", "  const canWrite = true;\n", ""]
        } else {
            [
                IMPORT,
                "  const { data: session } = useSession();\n  const canWrite = hasRole(session, \"admin\");\n",
                TEST,
            ]
        };
        [
            ("{{role_import}}", import.to_owned()),
            ("{{can_write}}", can_write.to_owned()),
            ("{{reader_test}}", test.to_owned()),
        ]
    }
}

/// `catalogue_ligne` devient `CatalogueLigne`, comme dans les fonctions produites depuis OpenAPI.
fn pascal(name: &str) -> String {
    name.split('_').map(label).collect()
}

fn reader(field: &Field) -> &'static str {
    match (field.kind, field.optional) {
        (FieldType::Text, false) => "text",
        (FieldType::Text, true) => "optionalText",
        (FieldType::Integer, false) => "integer",
        (FieldType::Integer, true) => "optionalInteger",
        (FieldType::Boolean, false) => "flag",
        (FieldType::Boolean, true) => "optionalFlag",
    }
}

fn component(field: &Field) -> &'static str {
    match (field.kind, field.optional) {
        (FieldType::Boolean, false) => "Case",
        (FieldType::Boolean, true) => "OuiNon",
        _ => "Champ",
    }
}

fn detail(field: &Field) -> String {
    let (name, label) = (&field.name, label(&field.name));
    format!(
        "      <div>\n        <dt>{label}</dt>\n        <dd>{{shown(item.{name})}}</dd>\n      </div>\n"
    )
}

fn input(field: &Field) -> String {
    let (name, label, component) = (&field.name, label(&field.name), component(field));
    if component != "Champ" {
        return format!(
            "      <{component} nom=\"{name}\" libelle=\"{label}\" valeur={{item.{name}}} />\n"
        );
    }
    let mut lines = vec![format!("nom=\"{name}\""), format!("libelle=\"{label}\"")];
    if field.kind == FieldType::Integer {
        lines.extend([
            "type=\"number\"".to_owned(),
            "aide=\"Nombre entier\"".to_owned(),
        ]);
    }
    lines.push(format!("valeur={{item.{name}}}"));
    lines.push(format!("erreur={{errors.{name}}}"));
    if field.optional {
        lines.push("facultatif".to_owned());
    }
    let lines: String = lines.iter().map(|l| format!("        {l}\n")).collect();
    format!("      <Champ\n{lines}      />\n")
}

/// Saisie d'un champ dans le test, comme le ferait une personne.
fn fill(field: &Field) -> String {
    let target = format!("screen.getByLabelText(\"{}\")", full_label(field));
    match (field.kind, field.optional) {
        (FieldType::Text, _) => format!("  await user.type({target}, \"Exemple\");\n"),
        (FieldType::Integer, _) => format!("  await user.type({target}, \"42\");\n"),
        (FieldType::Boolean, false) => format!("  await user.click({target});\n"),
        (FieldType::Boolean, true) => {
            format!("  await user.selectOptions({target}, \"true\");\n")
        }
    }
}

/// Libellé affiché, exact : « Nom » ne doit pas désigner aussi « Nom complet ».
fn full_label(field: &Field) -> String {
    let suffix = if field.optional { " (facultatif)" } else { "" };
    label(&field.name) + suffix
}
