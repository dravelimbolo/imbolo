import { expect, test } from "vitest";

{{input_import}}import { {{test_events}}open, screen, waitFor, within } from "../../../test/app";

const PATH = "/{{module}}/{{plural}}";
const ITEM = { id: 3, {{json_sample}}{{item_links}} };
const ADMIN = { id: 1, roles: ["admin"], permissions: [] };

/** Lien vers la fiche, présent dans chaque forme de liste. */
const sheet = () =>
  waitFor(() => {
    const isSheet = (link: HTMLElement) =>
      link.getAttribute("href")?.endsWith(`${PATH}/3/fiche`);
    const link = screen.getAllByRole("link").find(isSheet);
    if (!link) throw new Error("aucun lien vers la fiche");
    return link;
  });
const menu = () =>
  within(screen.getByRole("navigation", { name: "Menu principal" }));

test("liste les éléments et leurs pages", async () => {
  open(PATH, {
    "GET /auth/moi": [200, ADMIN],
    [`GET ${PATH}`]: [200, [ITEM], { "x-total-count": "21" }],
  });
  await sheet();
  screen.getByRole("link", { name: "Ajouter un élément" });
{{row_actions_test}}  screen.getByText("1 à 20 sur 21");
  screen.getByRole("link", { name: "Page suivante" });
  const current = screen.getByRole("link", { name: "Page 1" });
  expect(current.getAttribute("aria-current")).toBe("page");
});

test("ouvre la fiche, qui porte les actions", async () => {
  const { user } = open(PATH, {
    "GET /auth/moi": [200, ADMIN],
    [`GET ${PATH}`]: [200, [ITEM], { "x-total-count": "1" }],
    [`GET ${PATH}/3`]: [200, ITEM],
  });
  await user.click(await sheet());
  await screen.findByRole("article");
  screen.getByRole("link", { name: "Modifier" });
  screen.getByRole("link", { name: "Supprimer" });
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
  const section = menu().getByRole("link", { name: "{{title}}" });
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
