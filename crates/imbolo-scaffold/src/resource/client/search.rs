//! Recherche, ordre et filtres des listes, dans les trois clients.

use super::super::search::{filters, has_form, has_text, is_sortable};
use super::super::{Field, FieldType, Resource};
use super::choices::variable;
use super::{choices_list, when};

const TEST: &str = r#"test("cherche, puis efface la recherche", async () => {
  const { address, replies, sent, user } = open(`${PATH}?sort=-id&page=1`, {
    "GET /auth/moi": [200, ADMIN],
{{choices_replies}}    [`GET ${PATH}`]: [200, [ITEM], { "x-total-count": "50" }],
  });
  const label = "Texte à chercher";
  await user.type(await screen.findByLabelText(label), "a & b");
  replies[`GET ${PATH}`] = [200, []];
  await user.click(screen.getByRole("button", { name: "Rechercher" }));
  await screen.findByRole("heading", { name: "Aucun résultat" });
  const read = sent.filter(({ route }) => route === `GET ${PATH}`).at(-1);
  expect(read?.query).toEqual({ search: "a & b", sort: "-id", size: "20" });
  expect(address().searchParams.get("search")).toBe("a & b");
  expect(address().searchParams.get("sort")).toBe("-id");
  expect(address().searchParams.has("page")).toBe(false);
  expect(screen.getByLabelText<HTMLInputElement>(label).value).toBe("a & b");
  await user.click(screen.getByRole("link", { name: "Effacer la recherche" }));
  await waitFor(() => expect(address().search).toBe(""));
});

"#;
const REACT_FILTERS: &str = "
export function Filtres({ values }: { values: Parameters }) {
{queries}  return (
    <>
{inputs}    </>
  );
}
";
const REACT_SEARCH: &str = "
interface RechercheProps {
  criteria: Criteria;
  /** Absent pendant le chargement. */
  total?: number;
}

function Recherche({ criteria, total }: RechercheProps) {
  const navigate = useNavigate();
  const search = (form: FormData) =>
    navigate(withParameters(PATH, criteria.searched(form)));
  if (total === 0 && !criteria.isFiltered) return null;
  return (
    <form
      className=\"filtres\"
      role=\"search\"
      onSubmit={(event) => {
        event.preventDefault();
        void search(new FormData(event.currentTarget));
      }}
    >
      <Filtres values={criteria.values} />
      <Bouton genre=\"secondaire\">{t(\"Rechercher\")}</Bouton>
    </form>
  );
}
";
const REACT_FORM: &str = "      <Recherche
        key={JSON.stringify(criteria.values)}
        criteria={criteria}
        total={data?.total}
      />
";
const VUE_FORM: &str = "  <form
    v-if=\"!data || items.length > 0 || criteria.isFiltered\"
    :key=\"JSON.stringify(criteria.values)\"
    class=\"filtres\"
    role=\"search\"
    @submit=\"search(sent($event))\"
  >
{inputs}    <Bouton genre=\"secondaire\">{{ t(\"Rechercher\") }}</Bouton>
  </form>
";
const VUE_SEARCH: &str = "const search = (form: FormData) =>
  router.push({ path: PATH, query: criteria.value.searched(form) });
";
const ANGULAR_FORM: &str = "@if (!list.data() || items().length > 0 || criteria().isFiltered) {
  <!-- Une nouvelle adresse remplit de nouveau le formulaire. -->
  @for (values of [criteria().values]; track formKey()) {
    <form class=\"filtres\" role=\"search\" (submit)=\"search($event)\">
{inputs}      <button appBouton genre=\"secondaire\">{{ t(\"Rechercher\") }}</button>
    </form>
  }
}
";
const ANGULAR_SEARCH: &str = "  protected readonly flagOf = flagOf;
  protected readonly numberOf = numberOf;
  protected readonly formKey = computed(() =>
    JSON.stringify(this.criteria().values),
  );

  protected search(event: Event): void {
    const queryParams = this.criteria().searched(sent(event));
    void this.router.navigate([this.path], { queryParams });
  }
";

fn each(resource: &Resource, line: impl Fn(&Field) -> String) -> String {
    filters(resource).map(line).collect()
}

fn is_link(field: &Field) -> bool {
    field.target.is_some()
}

/// Composants du formulaire de recherche, dans l'ordre alphabétique.
fn components(resource: &Resource) -> Vec<&'static str> {
    let has = |kind| filters(resource).any(|field| field.kind == kind);
    let found = [
        (has_form(resource), "Bouton"),
        (has_text(resource), "Champ"),
        (filters(resource).any(is_link), "Choix"),
        (has(FieldType::Text), "ListeDeroulante"),
        (has(FieldType::Boolean), "OuiNon"),
    ];
    let found = found.into_iter().filter(|(is_used, _)| *is_used);
    found.map(|(_, name)| name).collect()
}

/// Composants des saisies d'une ressource et de sa recherche.
pub(super) fn with_fields(resource: &Resource) -> Vec<&'static str> {
    let mut found = components(resource);
    found.retain(|name| *name != "Bouton");
    found.extend(resource.components());
    found.sort_unstable();
    found.dedup();
    found
}

pub(super) fn values(resource: &Resource) -> Vec<(&'static str, String)> {
    let search = has_text(resource).then_some("\"search\"".to_owned());
    let names = filters(resource).map(|field| format!("\"{}\"", field.name));
    let names: Vec<_> = search.into_iter().chain(names).collect();
    let mut values = vec![
        ("{{client_filters}}", names.join(", ")),
        ("{{search_client_test}}", when(has_text(resource), TEST)),
    ];
    values.extend(react(resource));
    values.extend(vue(resource));
    values.extend(angular(resource));
    values
}

/// Lecture des valeurs de l'adresse que ces filtres emploient.
fn readers(resource: &Resource) -> Vec<&'static str> {
    let has = |wanted: fn(&Field) -> bool| filters(resource).any(wanted);
    let found = [
        (has(|field| field.kind == FieldType::Boolean), "flagOf"),
        (has(is_link), "numberOf"),
    ];
    let found = found.into_iter().filter(|(is_used, _)| *is_used);
    found.map(|(_, name)| name).collect()
}

/// Saisies de la recherche, dans le fichier qui change avec les champs.
fn react_filters(resource: &Resource) -> String {
    let queries = each(resource, |field| {
        if !is_link(field) {
            return String::new();
        }
        let (name, choices) = (&field.name, variable(field));
        format!("  const {choices} = useQuery(choicesOf(\"{name}\", numberOf(values.{name})));\n")
    });
    let text = "      <Champ nom=\"search\" libelle={t(\"Texte à chercher\")} type=\"search\" valeur={values.search} filtre />\n";
    let inputs = each(resource, |field| {
        let (name, label) = (&field.name, field.label());
        let common = format!("nom=\"{name}\" libelle={{t(\"{label}\")}}");
        if is_link(field) {
            let choices = variable(field);
            format!(
                "      <Choix {common} valeur={{numberOf(values.{name})}} choix={{{choices}.data}} erreur={{{choices}.error?.message}} filtre />\n"
            )
        } else if field.kind == FieldType::Text {
            let choices = choices_list(field, '"');
            format!(
                "      <ListeDeroulante {common} valeurs={{{choices}}} valeur={{values.{name}}} filtre />\n"
            )
        } else {
            format!("      <OuiNon {common} valeur={{flagOf(values.{name})}} filtre />\n")
        }
    });
    let inputs = when(has_text(resource), text) + &inputs;
    REACT_FILTERS
        .replace("{queries}", &queries)
        .replace("{inputs}", &inputs)
}

fn react(resource: &Resource) -> Vec<(&'static str, String)> {
    let has_form = has_form(resource);
    let is_sorted = resource.fields.iter().any(is_sortable);
    let filters = react_filters(resource);
    let mut read = readers(resource);
    if has_form {
        read.push("type Parameters");
    }
    if is_sorted {
        read.extend(["type Criteria", "withParameters"]);
    }
    let import = format!(
        "import {{ {} }} from \"../../../api/criteria\";\n",
        read.join(", ")
    );
    vec![
        ("{{react_filters}}", when(has_form, &filters)),
        ("{{react_criteria_import}}", when(!read.is_empty(), &import)),
        (
            "{{react_link_import}}",
            when(
                is_sorted || !resource.files.is_empty(),
                "import { Link } from \"react-router\";\n\n",
            ),
        ),
        (
            "{{react_headers_parameter}}",
            when(is_sorted, "{ criteria }: { criteria: Criteria }"),
        ),
        (
            "{{react_headers_attribute}}",
            when(is_sorted, " criteria={criteria}"),
        ),
        ("{{react_search}}", when(has_form, REACT_SEARCH)),
        ("{{react_form}}", when(has_form, REACT_FORM)),
        ("{{react_navigate}}", when(has_form, "useNavigate, ")),
        ("{{react_button}}", when(has_form, "Bouton, ")),
        ("{{react_fields}}", when(has_form, ", Filtres")),
    ]
}

/// Titre d'une colonne, avec un lien qui la trie.
pub(super) fn react_header(field: &Field) -> String {
    let (name, label) = (&field.name, field.label());
    if !is_sortable(field) {
        return format!("      <th scope=\"col\">{{t(\"{label}\")}}</th>\n");
    }
    format!(
        "      <th scope=\"col\" aria-sort={{criteria.direction(\"{name}\")}}><Link to={{withParameters(\"\", criteria.sorted(\"{name}\"))}}>{{t(\"{label}\")}}</Link></th>\n"
    )
}

pub(super) fn vue_header(field: &Field) -> String {
    let (name, label) = (&field.name, field.label());
    if !is_sortable(field) {
        return format!("        <th scope=\"col\">{{{{ t(\"{label}\") }}}}</th>\n");
    }
    format!(
        "        <th scope=\"col\" :aria-sort=\"criteria.direction('{name}')\"><RouterLink :to=\"{{ path: PATH, query: criteria.sorted('{name}') }}\">{{{{ t(\"{label}\") }}}}</RouterLink></th>\n"
    )
}

pub(super) fn angular_header(field: &Field) -> String {
    let (name, label) = (&field.name, field.label());
    if !is_sortable(field) {
        return format!("        <th scope=\"col\">{{{{ t(\"{label}\") }}}}</th>\n");
    }
    format!(
        "        <th scope=\"col\" [attr.aria-sort]=\"criteria().direction('{name}')\"><a [routerLink]=\"path\" [queryParams]=\"criteria().sorted('{name}')\">{{{{ t(\"{label}\") }}}}</a></th>\n"
    )
}

fn vue(resource: &Resource) -> Vec<(&'static str, String)> {
    let has_form = has_form(resource);
    let text = "    <Champ nom=\"search\" :libelle=\"t('Texte à chercher')\" type=\"search\" :valeur=\"criteria.values.search\" filtre />\n";
    let inputs = each(resource, |field| {
        let (name, label) = (&field.name, field.label());
        let common = format!("nom=\"{name}\" :libelle=\"t('{label}')\"");
        if is_link(field) {
            let choices = variable(field);
            format!(
                "    <Choix {common} :valeur=\"numberOf(criteria.values.{name})\" :choix=\"{choices}.data.value\" :erreur=\"{choices}.error.value?.message\" filtre />\n"
            )
        } else if field.kind == FieldType::Text {
            let choices = choices_list(field, '\'');
            format!(
                "    <ListeDeroulante {common} :valeurs=\"{choices}\" :valeur=\"criteria.values.{name}\" filtre />\n"
            )
        } else {
            format!("    <OuiNon {common} :valeur=\"flagOf(criteria.values.{name})\" filtre />\n")
        }
    });
    let inputs = when(has_text(resource), text) + &inputs;
    let queries = each(resource, |field| {
        if !is_link(field) {
            return String::new();
        }
        let (name, choices) = (&field.name, variable(field));
        format!(
            "const {choices} = useQuery(\n  computed(() => choicesOf(\"{name}\", numberOf(criteria.value.values.{name}))),\n);\n"
        )
    });
    let components = components(resource);
    let components: String = components.iter().map(|name| format!("{name}, ")).collect();
    let readers: String = readers(resource)
        .iter()
        .map(|name| format!(", {name}"))
        .collect();
    vec![
        (
            "{{vue_form}}",
            when(has_form, &VUE_FORM.replace("{inputs}", &inputs)),
        ),
        ("{{vue_search}}", when(has_form, VUE_SEARCH) + &queries),
        ("{{vue_router}}", when(has_form, ", useRouter")),
        (
            "{{vue_use_router}}",
            when(has_form, "const router = useRouter();\n"),
        ),
        (
            "{{search_import}}",
            when(has_form, "import { sent } from \"../../../api/form\";\n"),
        ),
        ("{{search_components}}", components),
        ("{{search_readers}}", readers),
        (
            "{{list_choices_of}}",
            when(filters(resource).any(is_link), "choicesOf, "),
        ),
    ]
}

fn angular(resource: &Resource) -> Vec<(&'static str, String)> {
    let has_form = has_form(resource);
    let text = "      <app-champ nom=\"search\" [libelle]=\"t('Texte à chercher')\" type=\"search\" [valeur]=\"values['search']\" filtre />\n";
    let inputs = each(resource, |field| {
        let (name, label) = (&field.name, field.label());
        let common = format!("nom=\"{name}\" [libelle]=\"t('{label}')\"");
        if is_link(field) {
            let choices = variable(field);
            format!(
                "      <app-choix {common} [valeur]=\"numberOf(values['{name}'])\" [choix]=\"{choices}.data()\" [erreur]=\"{choices}.error()?.message\" filtre />\n"
            )
        } else if field.kind == FieldType::Text {
            let choices = choices_list(field, '\'');
            format!(
                "      <app-liste-deroulante {common} [valeurs]=\"{choices}\" [valeur]=\"values['{name}']\" filtre />\n"
            )
        } else {
            format!("      <app-oui-non {common} [valeur]=\"flagOf(values['{name}'])\" filtre />\n")
        }
    });
    let inputs = when(has_text(resource), text) + &inputs;
    let queries = each(resource, |field| {
        if !is_link(field) {
            return String::new();
        }
        let (name, choices) = (&field.name, variable(field));
        format!(
            "  protected readonly {choices} = injectQuery(() =>\n    choicesOf(\"{name}\", numberOf(this.criteria().values[\"{name}\"])),\n  );\n"
        )
    });
    let mut search = ANGULAR_SEARCH.to_owned();
    for name in ["flagOf", "numberOf"] {
        if !readers(resource).contains(&name) {
            search = search.replace(&format!("  protected readonly {name} = {name};\n"), "");
        }
    }
    vec![
        (
            "{{angular_form}}",
            when(has_form, &ANGULAR_FORM.replace("{inputs}", &inputs)),
        ),
        ("{{angular_search}}", when(has_form, &search)),
        ("{{angular_list_choices}}", queries),
        ("{{angular_router}}", when(has_form, ", Router")),
        (
            "{{angular_inject_router}}",
            when(has_form, "  private readonly router = inject(Router);\n"),
        ),
    ]
}
