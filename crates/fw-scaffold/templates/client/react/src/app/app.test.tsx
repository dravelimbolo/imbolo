import { screen } from "@testing-library/react";
import { expect, test } from "vitest";

import { open } from "../test/app";

test("affiche l'accueil et une adresse inconnue", async () => {
  const { router } = open("/", {});
  await screen.findByRole("heading", { name: "Bienvenue" });
  await router.navigate("/nulle-part");
  await screen.findByRole("heading", { name: "Page introuvable" });
  expect(document.activeElement).toBe(screen.getByRole("main"));
});
