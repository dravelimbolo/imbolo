import { expect, test } from "vitest";

import { iconNamed } from "./icons";

test("choisit un dessin d'après le nom", () => {
  expect(iconNamed("Étiquettes")).toBe("tag");
  expect(iconNamed("Categories")).toBe("shapes");
  expect(iconNamed("Fait main")).toBe("hand");
  expect(iconNamed("Art de la table")).toBe("utensils");
  expect(iconNamed("Cours")).toBe("graduation-cap");
  expect(iconNamed("Awa Diallo")).toBeUndefined();
  expect(iconNamed("")).toBeUndefined();
});
