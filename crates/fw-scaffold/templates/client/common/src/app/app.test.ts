import { expect, test } from "vitest";

import { open, screen } from "../test/app";

test("affiche l'accueil et une adresse inconnue", async () => {
  const { go } = open("/", {});
  await screen.findByRole("heading", { name: "Bienvenue" });
  await go("/nulle-part");
  await screen.findByRole("heading", { name: "Page introuvable" });
  expect(document.activeElement).toBe(screen.getByRole("main"));
});
