//! Fichiers joints, dans les trois clients.

use super::super::{Attachment, Resource};
use super::{pascal, when};

const READER_TEST: &str = r#"
test("montre le fichier sans pouvoir le changer", async () => {
  open(`${PATH}/3/{{file_name}}`, {
    "GET /auth/moi": [200, { id: 2, roles: [], permissions: ["{{module}}.{{plural}}.voir"] }],
    [`GET ${PATH}/3`]: [200, item("avant.png")],
  });
  await screen.findByRole("img", { name: "avant.png" });
  expect(screen.queryByLabelText(LABEL)).toBeNull();
  expect(screen.queryByRole("button", { name: /fichier/ })).toBeNull();
});
"#;

const ACTIONS: &str = "  {name}: {
    label: t(\"{label}\"),
    send: (id: string, file: File) =>
      call(put{{Sdk}}ByIdFichiers{Name}({ path: { id }, query: { name: file.name }, body: file })),
    remove: (id: string) =>
      call<unknown>(delete{{Sdk}}ByIdFichiers{Name}({ path: { id } })),
  },
";

const REACT_ROUTE: &str = "    {
      path: \":id/{name}\",
      lazy: async () => ({
        Component: (await import(\"./Fichier\")).Fichier{Name},
      }),
    },
";
const VUE_ROUTE: &str = "    {
      path: \":id/{name}\",
      component: () => import(\"./Fichier.vue\"),
      props: ({ params }) => ({ id: params.id, champ: \"{name}\" }),
      meta: { title: `${t(\"{{label}}\")} : ${t(\"{label}\")}` },
    },
";
const ANGULAR_ROUTE: &str = "    {
      path: \":id/{name}\",
      title: `${t(\"{{label}}\")} : ${t(\"{label}\")} | {{project}}`,
      data: { champ: \"{name}\" },
      loadComponent: async () => (await import(\"./fichier\")).EcranFichier,
    },
";

fn fill(line: &str, file: &Attachment) -> String {
    line.replace("{name}", &file.name)
        .replace("{Name}", &pascal(&file.name))
        .replace("{label}", &file.label())
}

/// Fonctions produites depuis l'API, dans l'ordre alphabétique.
fn functions(resource: &Resource) -> String {
    let named = |verb: &str| {
        let line = format!("  {verb}{{{{Sdk}}}}ByIdFichiers{{Name}},\n");
        let files = resource.files.iter();
        files.map(|file| fill(&line, file)).collect::<Vec<_>>()
    };
    let mut lines = [named("delete"), named("put")].concat();
    lines.sort_unstable();
    lines.concat()
}

pub(super) fn values(resource: &Resource) -> Vec<(&'static str, String)> {
    let each = |line: &str| resource.files.iter().map(|file| fill(line, file)).collect();
    let first = resource.files.first();
    vec![
        ("{{files_functions}}", functions(resource)),
        ("{{files_actions}}", each(ACTIONS)),
        (
            "{{file_reader_test}}",
            when(!resource.is_public, READER_TEST),
        ),
        (
            "{{file_name}}",
            first.map(|file| file.name.clone()).unwrap_or_default(),
        ),
        (
            "{{react_file_screens}}",
            each("export const Fichier{Name} = () => <Ecran champ=\"{name}\" />;\n"),
        ),
        ("{{react_file_routes}}", each(REACT_ROUTE)),
        ("{{vue_file_routes}}", each(VUE_ROUTE)),
        ("{{angular_file_routes}}", each(ANGULAR_ROUTE)),
        (
            "{{react_file_headers}}",
            each("      <th scope=\"col\">{t(\"{label}\")}</th>\n"),
        ),
        (
            "{{react_file_cells}}",
            each(
                "      <td><Link to={`/{{module}}/{{plural}}/${item.id}/{name}`}>{item.{name}?.name ?? t(\"Aucun fichier\")}</Link></td>\n",
            ),
        ),
        (
            "{{vue_file_headers}}",
            each("        <th scope=\"col\">{{ t(\"{label}\") }}</th>\n"),
        ),
        (
            "{{vue_file_cells}}",
            each(
                "        <td><RouterLink :to=\"`${PATH}/${item.id}/{name}`\">{{ item.{name}?.name ?? t(\"Aucun fichier\") }}</RouterLink></td>\n",
            ),
        ),
        (
            "{{angular_file_headers}}",
            each("        <th scope=\"col\">{{ t(\"{label}\") }}</th>\n"),
        ),
        (
            "{{angular_file_cells}}",
            each(
                "          <td><a [routerLink]=\"[path, item.id, '{name}']\">{{ item.{name}?.name ?? t(\"Aucun fichier\") }}</a></td>\n",
            ),
        ),
    ]
}
