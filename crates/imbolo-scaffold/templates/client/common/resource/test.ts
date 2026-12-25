import { expect, test } from "vitest";

{{input_import}}import { {{test_events}}open, screen, waitFor } from "../../../test/app";

const PATH = "/{{module}}/{{plural}}";
const ITEM = { id: 3, {{json_sample}}{{item_links}} };
const ADMIN = { id: 1, roles: ["admin"], permissions: [] };

test("liste les éléments et leurs actions", async () => {
  open(PATH, {
    "GET /auth/moi": [200, ADMIN],
    [`GET ${PATH}`]: [200, [ITEM], { "x-total-count": "21" }],
  });
  await screen.findByRole("link", { name: "Modifier l'élément 3" });
  screen.getByRole("link", { name: "Ajouter un élément" });
  screen.getByText("{{title}}, page 1 sur 2");
  screen.getByRole("link", { name: "Page suivante" });
});
{{reader_test}}
test("montre l'erreur de chaque champ, puis enregistre", async () => {
  const { replies, sent, user } = open(`${PATH}/ajout`, {
    "GET /auth/moi": [200, ADMIN],
{{choices_replies}}    [`POST ${PATH}`]: [
      422,
      {
        kind: "invalid",
        message: "certains champs sont incorrects",
        fields: { {{first_field}}: "valeur refusée" },
      },
    ],
    [`GET ${PATH}`]: [200, [ITEM], { "x-total-count": "1" }],
  });
  const submit = { name: "Enregistrer l'élément" };
  await screen.findByRole("button", submit);
  const section = screen.getByRole("link", { name: "{{title}}" });
  expect(section.getAttribute("aria-current")).toBe("page");
{{fill}}  await user.click(screen.getByRole("button", submit));
  await screen.findByRole("alert");
{{field_error}}
  replies[`POST ${PATH}`] = [201, ITEM];
  await user.click(screen.getByRole("button", submit));
  await screen.findByText("L'élément est créé.");
  const creation = sent.filter(({ route }) => route === `POST ${PATH}`).at(-1);
  expect(creation?.body).toEqual({ {{json_sample}} });
});

test("garde l'ordre et la page dans l'adresse", async () => {
  const { address, sent, user } = open(`${PATH}?sort=-id&page=1`, {
    "GET /auth/moi": [200, ADMIN],
{{choices_replies}}    [`GET ${PATH}`]: [200, [ITEM], { "x-total-count": "50" }],
  });
  const next = await screen.findByRole("link", { name: "Page suivante" });
  await user.click(next);
  await waitFor(() => expect(address().search).toBe("?sort=-id&page=2"));
  const read = sent.filter(({ route }) => route === `GET ${PATH}`).at(-1);
  expect(read?.query).toEqual({ sort: "-id", page: "2", size: "20" });
});

{{search_client_test}}{{links_test}}test("supprime après confirmation", async () => {
  const { sent, user } = open(`${PATH}/3/suppression`, {
    "GET /auth/moi": [200, ADMIN],
    [`GET ${PATH}/3`]: [200, ITEM],
    [`GET ${PATH}`]: [200, []],
    [`DELETE ${PATH}/3`]: [204],
  });
  const button = { name: "Supprimer l'élément" };
  await user.click(await screen.findByRole("button", button));
  await screen.findByText("L'élément est supprimé.");
  await waitFor(() => screen.getByRole("heading", { name: "Aucun élément" }));
  expect(sent.some(({ route }) => route === `DELETE ${PATH}/3`)).toBe(true);
});
