import { expect, test } from "vitest";

import { open, screen, waitFor } from "../test/app";

test("affiche l'accueil et une adresse inconnue", async () => {
  const { go } = open("/", {});
  await screen.findByRole("heading", { name: "Bienvenue dans Imbolo" });
  await go("/nulle-part");
  await screen.findByRole("heading", { name: "Page introuvable" });
  const main = screen.getByRole("main");
  await waitFor(() => expect(document.activeElement).toBe(main));
});
