/** Texte d'une valeur dans une liste. */
export function shown(value: string | number | boolean | null | undefined) {
  if (typeof value === "boolean") return value ? "Oui" : "Non";
  return value?.toString() ?? "Non renseigné";
}
