import { File } from "node:buffer";

import { expect, test, vi } from "vitest";

import { open, screen, waitFor } from "../../../test/app";

const PATH = "/{{module}}/{{plural}}";
const CONTENT = `${PATH}/3/fichiers/{{file_name}}`;
const ADMIN = { id: 1, roles: ["admin"], permissions: [] };
const LABEL = "Choisir un fichier";
const SEND = { name: "Envoyer le fichier" };

const item = (name?: string) => ({
  id: 3,
  {{json_sample}}{{item_links}},
  {{file_name}}: name ? { name, media_type: "image/png", size: 5 } : null,
});

/** Vitest ne sait pas lire un fichier de jsdom : celui-ci vient de Node. */
const image = (name: string) =>
  new File(["image"], name) as unknown as globalThis.File;

/** Vérifiée par jsdom, une saisie obligatoire resterait vide malgré le fichier. */
const field = async () => {
  const input = await screen.findByLabelText<HTMLInputElement>(LABEL);
  expect(input.required).toBe(true);
  input.required = false;
  return input;
};

test("remplace une image, visible aussitôt", async () => {
  const { replies, sent, user } = open(`${PATH}/3/fiche`, {
    "GET /auth/moi": [200, ADMIN],
{{choices_replies}}    [`GET ${PATH}`]: [200, [item("avant.png")], { "x-total-count": "1" }],
    [`GET ${PATH}/3`]: [200, item("avant.png")],
    [`PUT ${CONTENT}`]: [200, item("après.png").{{file_name}}],
  });
  await user.click(await screen.findByRole("link", { name: "avant.png" }));
  const before = (await screen.findByRole("img")).getAttribute("src");
  expect(new URL(before ?? "").pathname).toBe(`/api/v1${CONTENT}`);

  replies[`GET ${PATH}/3`] = [200, item("après.png")];
  const input = await field();
  const emptied = vi.fn();
  input.form?.addEventListener("reset", emptied);
  await user.upload(input, image("après.png"));
  await user.click(screen.getByRole("button", SEND));
  await screen.findByRole("link", { name: "après.png" });
  expect(screen.getByRole("img").getAttribute("src")).not.toBe(before);
  await waitFor(() => expect(emptied).toHaveBeenCalledOnce());

  const request = sent.find(({ route }) => route === `PUT ${CONTENT}`);
  expect(request?.query).toEqual({ name: "après.png" });
  expect(request?.body).toEqual({
    type: "application/octet-stream",
    content: "image",
  });
});

test("explique un refus, puis retire le fichier", async () => {
  const { replies, user } = open(`${PATH}/3/{{file_name}}`, {
    "GET /auth/moi": [200, ADMIN],
    [`GET ${PATH}/3`]: [200, item("avant.png")],
    [`PUT ${CONTENT}`]: [413, { kind: "too_large", message: "trop lourd" }],
    [`DELETE ${CONTENT}`]: [204],
  });
  const input = await field();
  await user.upload(input, image("grand.png"));
  await user.click(screen.getByRole("button", SEND));
  await screen.findByText("trop lourd");

  replies[`GET ${PATH}/3`] = [200, item()];
  await user.click(screen.getByRole("button", { name: "Retirer le fichier" }));
  await screen.findByText("Aucun fichier");
  expect(screen.queryByRole("img")).toBeNull();
  expect(screen.queryByRole("button", { name: /Retirer/ })).toBeNull();
});
{{file_reader_test}}
