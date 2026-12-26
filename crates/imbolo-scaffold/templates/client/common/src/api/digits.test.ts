import { expect, test } from "vitest";

import { boxesOf, digitsOf } from "./digits";

test("garde six chiffres au plus", () => {
  expect(digitsOf("123 456")).toBe("123456");
  expect(digitsOf("12-34-56-78")).toBe("123456");
  expect(digitsOf("abc")).toBe("");
});

test("montre la case du prochain chiffre", () => {
  const shown = (code: string) =>
    boxesOf(code).map(({ digit, active }) => (active ? `[${digit}]` : digit));
  expect(shown("")).toEqual(["[]", "", "", "", "", ""]);
  expect(shown("12")).toEqual(["1", "2", "[]", "", "", ""]);
  expect(shown("123456")).toEqual(["1", "2", "3", "4", "5", "[6]"]);
});
