/** Au-delà, les rubriques passent sous « Plus » : un menu court se lit d'un regard. */
const VISIBLE = 5;

/** Rubriques montrées, puis celles rangées sous « Plus ». */
export function splitMenu<T>(links: T[]): { shown: T[]; hidden: T[] } {
  // Un seul lien caché ne mérite pas un menu.
  const count = links.length > VISIBLE + 1 ? VISIBLE : links.length;
  return { shown: links.slice(0, count), hidden: links.slice(count) };
}
