import { expect, test } from "vitest";

import { Criteria, pagesAround, withParameters } from "./criteria";

const read = (query: string) => {
  const parameters = new URLSearchParams(query);
  return new Criteria((name) => parameters.get(name), ["search", "actif"]);
};

test("garde les critères d'une page à l'autre", () => {
  const list = read("search=l'été & %26&sort=-prix&page=2&avis=cree");
  expect(list.page).toBe(2);
  expect(list.isFiltered).toBe(true);
  expect(list.isNarrowed).toBe(false);
  expect(read("actif=true").isNarrowed).toBe(true);
  expect(list.at(0)).toEqual({ search: "l'été", sort: "-prix" });
  expect(list.at(3)).toEqual({ search: "l'été", sort: "-prix", page: "3" });
  expect(withParameters("/produits", { search: "a&b" })).toBe(
    "/produits?search=a%26b",
  );
  expect(read("page=-1&search=+").at(0)).toEqual({});
  expect(withParameters("/produits", {})).toBe("/produits");
});

test("inverse l'ordre au second clic", () => {
  expect(read("page=4").sorted("prix")).toEqual({ sort: "prix" });
  const ascending = read("sort=prix");
  expect(ascending.direction("prix")).toBe("ascending");
  expect(ascending.sorted("prix")).toEqual({ sort: "-prix" });
  expect(read("sort=-prix").direction("prix")).toBe("descending");
  expect(read("sort=-prix").direction("nom")).toBe("none");
  expect(ascending.isFiltered).toBe(false);
});

test("repart de la première page à chaque recherche", () => {
  const form = new FormData();
  form.set("search", " lampe ");
  form.set("actif", "");
  const list = read("search=table&actif=true&sort=prix&page=3");
  expect(list.searched(form)).toEqual({ search: "lampe", sort: "prix" });
});

test("propose les pages utiles", () => {
  const shown = (page: number, count: number) =>
    pagesAround(page, count)
      .map((number) => number ?? "…")
      .join(" ");
  expect(shown(0, 0)).toBe("");
  expect(shown(0, 1)).toBe("0");
  expect(shown(0, 9)).toBe("0 1 … 8");
  expect(shown(2, 9)).toBe("0 1 2 3 … 8");
  expect(shown(5, 9)).toBe("0 … 4 5 6 7 8");
});
