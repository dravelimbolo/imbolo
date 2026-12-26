import { expect, test } from "vitest";

import { splitMenu } from "./sections";

test("range les dernières rubriques sous « Plus »", () => {
  expect(splitMenu([1, 2, 3, 4, 5, 6]).hidden).toEqual([]);
  expect(splitMenu([1, 2, 3, 4, 5, 6, 7])).toEqual({
    shown: [1, 2, 3, 4, 5],
    hidden: [6, 7],
  });
});
