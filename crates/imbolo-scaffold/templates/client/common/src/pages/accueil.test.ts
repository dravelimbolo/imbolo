import { expect, test, vi } from "vitest";

import { open, screen } from "../test/app";
import { line, steps } from "./steps";

const buttons = () => screen.findAllByRole("button", { name: /^Copier / });

test("copie chaque commande et le chemin, sans rien ajouter", async () => {
  const { user } = open("/", {});
  const copied: string[] = [];
  for (const button of await buttons()) {
    await user.click(button);
    copied.push(await navigator.clipboard.readText());
  }
  expect(copied.slice(0, 4)).toEqual(steps.map(line));
  expect(copied[2]).toBe("fw migrate");
  expect(copied[4]).toMatch(/^client\/src\/pages\/accueil\.(tsx|vue|html)$/i);
  expect(copied).toHaveLength(5);
});

test("sélectionne la commande si le navigateur refuse la copie", async () => {
  const { user } = open("/", {});
  const [button] = await buttons();
  vi.spyOn(navigator.clipboard, "writeText").mockRejectedValue(new Error());
  await user.click(button!);
  await screen.findByText(/^Copie automatique indisponible/);
  expect(window.getSelection()?.toString()).toBe("fw add auth");
});
