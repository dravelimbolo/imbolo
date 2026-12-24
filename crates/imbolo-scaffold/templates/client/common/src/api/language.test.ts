import { expect, test } from "vitest";

import { choose, t } from "./language";

test("choisit la langue comme l'API", () => {
  const known = ["fr", "en", "pt-BR"];
  expect(choose("a=1; langue=en", ["fr"], known)).toBe("en");
  expect(choose("", ["de", "en-GB", "fr"], known)).toBe("en");
  expect(choose("", ["pt-br"], known)).toBe("pt-BR");
  // Une langue que le projet ne déclare pas est ignorée.
  expect(choose("langue=de", [], known)).toBe("fr");
  expect(choose("langue=en", ["en"], [])).toBe("fr");
});

test("place les valeurs sans les interpréter", () => {
  expect(t("Essai {id}", { id: "{id} $&" })).toBe("Essai {id} $&");
  expect(t("Essai sans traduction")).toBe("Essai sans traduction");
});
