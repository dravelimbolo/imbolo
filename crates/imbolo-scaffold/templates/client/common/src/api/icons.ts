/** Choix d'un dessin d'après un nom, comme dans les pages du serveur. */

import { icons } from "../generated/icons";

const drawings = new Map(
  icons.flatMap(([icon, names]) => names.map((name) => [name, icon])),
);
const phrases = [...drawings.keys()].filter((name) => name.includes(" "));

/** Dessin qui convient à un nom, en français ou en anglais, ou undefined. */
export function iconNamed(name: string): string | undefined {
  const words = plain(name).split(/[^\p{L}\p{N}]+/u);
  const known = words.filter(Boolean).map(singular);
  const phrase = known.join(" ");
  const expression = phrases.find((text) => phrase.includes(text));
  const found = [phrase, expression, ...known].find(
    (text) => text !== undefined && drawings.has(text),
  );
  return found === undefined ? undefined : drawings.get(found);
}

const plain = (name: string) =>
  name.toLowerCase().normalize("NFD").replace(/\p{M}/gu, "");

/** `cours` et `avis` s'écrivent déjà ainsi au singulier. */
function singular(word: string): string {
  if (drawings.has(word)) return word;
  const english = word.replace(/ies$/, "y");
  return drawings.has(english) ? english : word.replace(/[sx]$/, "");
}
