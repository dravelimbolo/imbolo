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

  replies["POST /auth/connexion"] = [
    200,
    { id: 7, roles: [], permissions: [] },
  ];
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

test("affiche le mot de passe à la demande et le masque à l'envoi", async () => {
  const { user } = open("/auth/connexion", {
    "GET /auth/moi": [401, refused],
    "POST /auth/connexion": [
      401,
      { kind: "unauthenticated", message: "identifiants incorrects" },
    ],
  });
  await user.type(
    await screen.findByLabelText("Adresse électronique"),
    "ada@exemple.fr",
  );
  const password = screen.getByLabelText<HTMLInputElement>("Mot de passe");
  await user.type(password, "une phrase");
  const eye = screen.getByRole("button", { name: "Afficher le mot de passe" });
  expect(password.type).toBe("password");
  await user.click(eye);
  await waitFor(() => expect(password.type).toBe("text"));
  expect(eye.getAttribute("aria-pressed")).toBe("true");
  await user.click(screen.getByRole("button", { name: "Se connecter" }));
  await waitFor(() => expect(password.type).toBe("password"));
});

test("range le code dans six cases ou accepte un code de secours", async () => {
  const { sent, user } = open("/auth/connexion", {
    "GET /auth/moi": [401, refused],
    "POST /auth/connexion": [
      422,
      {
        kind: "invalid",
        message: "code incorrect",
        fields: { code: "code incorrect" },
      },
    ],
  });
  await user.type(
    await screen.findByLabelText("Adresse électronique"),
    "ada@exemple.fr",
  );
  await user.type(screen.getByLabelText("Mot de passe"), "une phrase");
  await user.click(screen.getByText("J'utilise la double authentification"));
  const code = screen.getByLabelText<HTMLInputElement>("Code à 6 chiffres");
  await user.click(code);
  await user.paste("12a3 4567");
  await waitFor(() => expect(code.value).toBe("123456"));
  await user.click(screen.getByRole("button", { name: "Se connecter" }));
  await waitFor(() =>
    expect(sent.at(-1)?.body).toMatchObject({ code: "123456" }),
  );

  await user.click(
    screen.getByRole("button", { name: "Utiliser un code de secours" }),
  );
  const backup =
    await screen.findByLabelText<HTMLInputElement>("Code de secours");
  expect(backup.value).toBe("");
  await user.type(backup, "abcd-1234");
  expect(backup.value).toBe("abcd-1234");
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
