//! Lecture des éléments proposés pour chaque lien, dans les trois clients.

use super::super::{Field, Resource};
use super::{pascal, when};

const QUERY: &str = "
export const choicesOf = (name: keyof typeof choices, current?: number | null) =>
  queryOptions({
    queryKey: [...KEY, \"choices\", name, current ?? null],
    queryFn: () => choices[name](current ?? undefined),
  });
";
const REACT: &str = "  const {variable} = useQuery(choicesOf(\"{name}\", item.{name}));\n";
const VUE: &str = "const { data: {variable}, error: {error} } = useQuery(
  computed(() => choicesOf(\"{name}\", item.value?.{name})),
);
";
const ANGULAR: &str = "  protected readonly {variable} = injectQuery(() =>
    choicesOf(\"{name}\", this.found.data()?.{name}),
  );
";

/// Un lien reste enregistré si la liste de choix manque, ou arrive après l'affichage.
const TEST: &str = r#"test.each([
  { choices: [], shown: "Choix {base}" },
  {
    choices: [
      { id: 7, label: "Autre choix" },
      { id: 42, label: "Choix {base}" },
    ],
    shown: "Autre choix",
  },
])("garde un lien que la personne n'a pas changé", async (given) => {
  const isMissing = given.choices.length === 0;
  const { sent, user } = open(`${PATH}/3`, {
    "GET /auth/moi": [200, ADMIN],
    [`GET ${PATH}/3`]: [200, ITEM],
    [`GET ${PATH}/choix/{name}`]: [isMissing ? 404 : 200, given.choices],
    [`PUT ${PATH}/3`]: [200, ITEM],
    [`GET ${PATH}`]: [200, [ITEM], { "x-total-count": "1" }],
  });
  await screen.findByRole("option", { name: given.shown });
  await user.click(
    screen.getByRole("button", { name: "Enregistrer l'élément" }),
  );
  await screen.findByText("Les modifications sont enregistrées.");
  const change = sent.find(({ route }) => route === `PUT ${PATH}/3`);
  expect(change?.body).toMatchObject({ {name}: 42 });
});

"#;

/// `code_postal` devient `codePostal`.
fn camel(name: &str) -> String {
    let text = pascal(name);
    let mut letters = text.chars();
    let first = letters.next().map(|letter| letter.to_ascii_lowercase());
    first.into_iter().chain(letters).collect()
}

/// Variable qui contient les éléments proposés pour ce lien.
pub(super) fn variable(field: &Field) -> String {
    format!("{}Choices", camel(field.base()))
}

/// Variable qui contient l'erreur de leur lecture, dans Vue.
pub(super) fn load_error(field: &Field) -> String {
    format!("{}Error", camel(field.base()))
}

/// Fonction produite depuis la documentation de l'API.
fn function(field: &Field) -> String {
    format!("get{{{{Sdk}}}}Choix{}", pascal(&field.name))
}

fn reader(field: &Field) -> String {
    format!(
        "  {}: (current?: number) =>\n    call({}({{ query: {{ current }} }})),\n",
        field.name,
        function(field)
    )
}

fn query(template: &str, field: &Field) -> String {
    template
        .replace("{variable}", &variable(field))
        .replace("{error}", &load_error(field))
        .replace("{name}", &field.name)
        .replace("{base}", field.base())
}

pub(super) fn values(resource: &Resource) -> Vec<(&'static str, String)> {
    let links = || {
        let fields = resource.fields.iter();
        fields.filter(|field| field.target.is_some())
    };
    let has_links = links().next().is_some();
    let each = |line: &dyn Fn(&Field) -> String| links().map(line).collect::<String>();
    let readers = each(&reader);
    let readers = format!(
        "/** Éléments proposés pour chaque lien, avec celui déjà enregistré. */\nexport const choices = {{\n{readers}}};\n\n"
    );
    let reply = |field: &Field| {
        let (name, base) = (&field.name, field.base());
        format!(
            "    [`GET ${{PATH}}/choix/{name}`]: [200, [{{ id: 42, label: \"Choix {base}\" }}]],\n"
        )
    };
    let react = "import { useQuery } from \"@tanstack/react-query\";\n\n";
    vec![
        (
            "{{choices_functions}}",
            each(&|field| format!("  {},\n", function(field))),
        ),
        ("{{client_choices}}", when(has_links, &readers)),
        ("{{choices_import}}", when(has_links, "choices, ")),
        ("{{choices_of}}", when(has_links, "choicesOf, ")),
        ("{{choices_query}}", when(has_links, QUERY)),
        (
            "{{item_links}}",
            each(&|field| format!(", {0}: \"Choix {0}\"", field.base())),
        ),
        ("{{choices_replies}}", each(&reply)),
        (
            "{{links_test}}",
            links()
                .next()
                .map(|field| query(TEST, field))
                .unwrap_or_default(),
        ),
        ("{{react_query_import}}", when(has_links, react)),
        (
            "{{react_choices_import}}",
            when(has_links, "import { choicesOf } from \"./queries\";\n"),
        ),
        ("{{react_choices}}", each(&|field| query(REACT, field))),
        ("{{vue_choices}}", each(&|field| query(VUE, field))),
        ("{{angular_choices}}", each(&|field| query(ANGULAR, field))),
    ]
}
