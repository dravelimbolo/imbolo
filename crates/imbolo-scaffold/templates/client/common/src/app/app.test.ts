import { expect, test } from "vitest";

import { open, screen, waitFor } from "../test/app";

test("affiche l'accueil et une adresse inconnue", async () => {
  const { go } = open("/", {});
  await waitFor(() =>
    expect(screen.getByRole("main").textContent.trim()).not.toBe(""),
  );
  expect(
    screen.queryByRole("heading", { name: "Page introuvable" }),
  ).toBeNull();
  await go("/nulle-part");
  await screen.findByRole("heading", { name: "Page introuvable" });
  const main = screen.getByRole("main");
  await waitFor(() => expect(document.activeElement).toBe(main));
});
