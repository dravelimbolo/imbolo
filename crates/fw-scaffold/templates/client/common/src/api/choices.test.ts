import { expect, test } from "vitest";

import { withCurrent } from "./choices";

test("garde l'élément déjà enregistré parmi les choix", () => {
  const choices = [{ id: 1, label: "Un" }];
  expect(withCurrent(choices, 1, "Un")).toBe(choices);
  expect(withCurrent(choices, null)).toBe(choices);
  expect(withCurrent(undefined, 7, "Sept")).toEqual([{ id: 7, label: "Sept" }]);
  expect(withCurrent(choices, 7)).toEqual([{ id: 7, label: "7" }, ...choices]);
});
