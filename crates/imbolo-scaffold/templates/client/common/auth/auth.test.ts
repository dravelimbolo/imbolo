import { expect, test } from "vitest";

import { nextPage } from "../../api/accounts";
import { open, screen, waitFor } from "../../test/app";

const refused = { kind: "unauthenticated", message: "connexion requise" };

test("connecte puis déconnecte une personne", async () => {
  const { replies, sent, user } = open("/auth/connexion", {
    "GET /auth/moi": [401, refused],
    "POST /auth/connexion": [
      401,
      { kind: "unauthenticated", message: "identifiants incorrects" },
    ],
    "POST /auth/deconnexion": [204],
  });
  await user.type(
    await screen.findByLabelText("Adresse électronique"),
    "ada@exemple.fr",
  );
  await user.type(screen.getByLabelText("Mot de passe"), "une phrase");
  await user.click(screen.getByRole("button", { name: "Se connecter" }));
  expect((await screen.findByRole("alert")).textContent).toContain(
    "identifiants incorrects",
  );

  replies["POST /auth/connexion"] = [200, { id: 7, roles: [], permissions: [] }];
  await user.click(screen.getByRole("button", { name: "Se connecter" }));
  await screen.findByRole("button", { name: "Se déconnecter" });
  await waitFor(() =>
    expect(screen.queryByLabelText("Mot de passe")).toBeNull(),
  );
  const connections = sent.filter(
    ({ route }) => route === "POST /auth/connexion",
  );
  expect(connections.at(-1)).toEqual({
    route: "POST /auth/connexion",
    query: {},
    body: { email: "ada@exemple.fr", password: "une phrase", code: null },
  });

  await user.click(screen.getByRole("button", { name: "Se déconnecter" }));
  await screen.findByRole("link", { name: "Se connecter" });
});

test("n'ouvre jamais un autre site après la connexion", () => {
  const next = (suite: string) => nextPage(new URLSearchParams({ suite }));
  expect(next("/catalogue/produits?page=2")).toBe("/catalogue/produits?page=2");
  for (const suite of [
    "https://mechant.fr",
    "//mechant.fr",
    "/\\mechant.fr",
    "/\t/mechant.fr",
    "/\n/mechant.fr",
  ])
    expect(next(suite)).toBe("/");
});
