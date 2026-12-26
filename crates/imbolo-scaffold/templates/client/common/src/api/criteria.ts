/** Recherche, ordre et filtres d'une liste, gardés dans l'adresse. */

/** Paramètres d'une adresse. */
export type Parameters = Record<string, string>;

export class Criteria {
  /** Numéro de la page. La première porte le numéro 0. */
  readonly page: number;
  /** Critères remplis, ordre compris. */
  readonly values: Parameters;
  private readonly filters: readonly string[];

  /** `filters` : paramètres qui réduisent la liste. Les autres sont ignorés. */
  constructor(
    read: (name: string) => string | null | undefined,
    filters: readonly string[],
  ) {
    this.filters = filters;
    this.page = Math.max(0, Math.trunc(Number(read("page"))) || 0);
    this.values = filled([...filters, "sort"], read);
  }

  /** Vrai si un critère réduit la liste. */
  get isFiltered(): boolean {
    return this.filters.some((name) => this.values[name]);
  }

  /** Vrai si un filtre, en plus du texte cherché, réduit la liste. */
  get isNarrowed(): boolean {
    return this.filters.some((name) => name !== "search" && this.values[name]);
  }

  /** Paramètres d'une page, avec les mêmes critères. */
  at(page: number): Parameters {
    return page > 0 ? { ...this.values, page: page.toString() } : this.values;
  }

  /** Paramètres de la première page triée sur cette colonne. Un second clic inverse l'ordre. */
  sorted(column: string): Parameters {
    const isAscending = this.values.sort === column;
    return { ...this.values, sort: isAscending ? `-${column}` : column };
  }

  /** Valeur de `aria-sort` pour cette colonne. */
  direction(column: string): "ascending" | "descending" | "none" {
    if (this.values.sort === column) return "ascending";
    return this.values.sort === `-${column}` ? "descending" : "none";
  }

  /** Paramètres d'une nouvelle recherche, qui repart de la première page. */
  searched(form: FormData): Parameters {
    const read = (name: string) => {
      const value = name === "sort" ? this.values.sort : form.get(name);
      return typeof value === "string" ? value : undefined;
    };
    return filled([...this.filters, "sort"], read);
  }
}

function filled(
  names: readonly string[],
  read: (name: string) => string | null | undefined,
): Parameters {
  const values = names.map((name) => [name, read(name)?.trim() ?? ""] as const);
  return Object.fromEntries(values.filter(([, value]) => value !== ""));
}

/** Pages proposées : la première, la dernière et celles autour. `null` marque un saut. */
export function pagesAround(page: number, count: number): (number | null)[] {
  const wanted = [0, page - 1, page, page + 1, count - 1];
  const numbers = [...new Set(wanted)]
    .filter((number) => number >= 0 && number < count)
    .sort((one, other) => one - other);
  return numbers.flatMap((number, index) => {
    const gap = number - (numbers[index - 1] ?? number);
    if (gap === 2) return [number - 1, number];
    return gap > 2 ? [null, number] : [number];
  });
}

/** Écrit des paramètres à la suite d'une adresse. */
export function withParameters(path: string, parameters: Parameters): string {
  const query = new URLSearchParams(parameters).toString();
  return query ? `${path}?${query}` : path;
}

/** Lit un filtre oui ou non. */
export function flagOf(text: string | undefined): boolean | null {
  return text === undefined ? null : text === "true";
}

/** Lit l'identifiant d'un élément lié. */
export function numberOf(text: string | undefined): number | null {
  return Number(text) || null;
}
